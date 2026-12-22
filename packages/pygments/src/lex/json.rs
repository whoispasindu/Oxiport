//! The lexer for JSON, which has no rules.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

use super::engine::Token;
use crate::kind::Kind;

#[derive(Clone, Copy)]
struct Kinds {
    comment: Kind,
    comment_block: Kind,
    constant: Kind,
    error: Kind,
    float: Kind,
    integer: Kind,
    key: Kind,
    punctuation: Kind,
    string: Kind,
    whitespace: Kind,
}

struct Scanner<'a> {
    text: &'a str,
    kinds: Kinds,
    tokens: Vec<Token>,
    /// The first token that depends on whether a colon follows.
    waiting: Option<usize>,
}

/// The tokens of a JSON text.
pub fn scan(py: Python<'_>, text: &str) -> PyResult<Vec<Token>> {
    let mut scanner = Scanner {
        text,
        kinds: Kinds::load(py)?,
        tokens: Vec::new(),
        waiting: None,
    };
    Ok(py.detach(|| {
        let mut at = 0;
        while let Some(end) = scanner.next(at) {
            at = end;
        }
        scanner.tokens
    }))
}

impl Kinds {
    fn load(py: Python<'_>) -> PyResult<Self> {
        static KINDS: PyOnceLock<Kinds> = PyOnceLock::new();
        KINDS.get_or_try_init(py, || Self::find(py)).copied()
    }

    fn find(py: Python<'_>) -> PyResult<Self> {
        let token = py.import("oxiport_pygments.token")?;
        let kind = |path: &str| {
            let mut names = path.split('.');
            let object = names.try_fold(token.clone().into_any(), |object, name| {
                object.getattr(name)
            })?;
            PyResult::Ok(Kind::of(&object))
        };
        Ok(Self {
            comment: kind("Comment.Single")?,
            comment_block: kind("Comment.Multiline")?,
            constant: kind("Keyword.Constant")?,
            error: kind("Error")?,
            float: kind("Number.Float")?,
            integer: kind("Number.Integer")?,
            key: kind("Name.Tag")?,
            punctuation: kind("Punctuation")?,
            string: kind("String.Double")?,
            whitespace: kind("Whitespace")?,
        })
    }
}

impl Scanner<'_> {
    /// Add the token at a position. Return its end, or None at the end of the text.
    fn next(&mut self, start: usize) -> Option<usize> {
        let ch = self.text.get(start..)?.chars().next()?;
        if !matches!(ch, '"' | '/' | ' ' | '\t' | '\n' | '\r') {
            self.settle(ch == ':');
        }
        let (kind, end) = match ch {
            '"' => match self.string_end(start + 1) {
                Some(end) => {
                    self.waiting.get_or_insert(self.tokens.len());
                    (self.kinds.string, end)
                }
                None => (self.kinds.error, self.text.len()),
            },
            ' ' | '\t' | '\n' | '\r' => {
                let end = self.run(start, |byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
                (self.kinds.whitespace, end)
            }
            'f' | 'n' | 't' => {
                let end = self.run(start, |byte| b"truefalsn".contains(&byte));
                (self.kinds.constant, end)
            }
            '-' | '0'..='9' => self.number(start),
            ':' | '{' | '}' | '[' | ']' | ',' => {
                let end = self.run(start + 1, |byte| b"{}[],".contains(&byte));
                (self.kinds.punctuation, end)
            }
            '/' => self.comment(start),
            _ => (self.kinds.error, start + ch.len_utf8()),
        };
        self.tokens.push(Token { start, end, kind });
        Some(end)
    }

    /// Decide about the strings that were waiting: before a colon they are keys.
    fn settle(&mut self, are_keys: bool) {
        let Some(first) = self.waiting.take().filter(|_| are_keys) else {
            return;
        };
        for token in self.tokens.iter_mut().skip(first) {
            if token.kind == self.kinds.string {
                token.kind = self.kinds.key;
            }
        }
    }

    /// The end of a run of bytes.
    fn run(&self, start: usize, is_part: impl Fn(u8) -> bool) -> usize {
        let rest = self.text.as_bytes().get(start..).unwrap_or_default();
        let length = rest.iter().position(|&byte| !is_part(byte));
        start + length.unwrap_or(rest.len())
    }

    /// The end of a string, or None if it is not closed.
    fn string_end(&self, start: usize) -> Option<usize> {
        let mut at = start;
        loop {
            at = self.run(at, |byte| byte != b'"' && byte != b'\\');
            let rest = self.text.get(at..)?;
            if rest.starts_with('"') {
                return Some(at + 1);
            }
            let escaped = rest.chars().nth(1)?;
            at += 1 + escaped.len_utf8();
            if escaped == 'u' {
                at = self.after_digits(at)?;
            }
        }
    }

    /// The position after up to four digits. A character that is no digit belongs to the escape too.
    fn after_digits(&self, start: usize) -> Option<usize> {
        let rest = self.text.get(start..)?;
        let mut at = start;
        for ch in rest.chars().take(4) {
            at += ch.len_utf8();
            if !ch.is_ascii_hexdigit() {
                break;
            }
        }
        Some(at)
    }

    fn number(&self, start: usize) -> (Kind, usize) {
        let is_float = |byte| b".eE+".contains(&byte);
        let end = self.run(start, |byte| {
            byte == b'-' || byte.is_ascii_digit() || is_float(byte)
        });
        let number = self.text.as_bytes().get(start..end).unwrap_or_default();
        let kind = if number.iter().any(|&byte| is_float(byte)) {
            self.kinds.float
        } else {
            self.kinds.integer
        };
        (kind, end)
    }

    fn comment(&mut self, start: usize) -> (Kind, usize) {
        let rest = self.text.get(start..).unwrap_or_default();
        if rest.starts_with("//") {
            let end = self.run(start, |byte| byte != b'\n');
            return (self.kinds.comment, end);
        }
        let Some(inside) = rest.strip_prefix("/*") else {
            self.settle(false);
            return (self.kinds.error, start + 1);
        };
        match inside.find("*/") {
            Some(length) => (self.kinds.comment_block, start + length + 4),
            None => (self.kinds.error, self.text.len()),
        }
    }
}
