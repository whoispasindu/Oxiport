//! Splits CSS into tokens, as `parse_component_value_list` does.

mod names;
mod urls;

use std::borrow::Cow;

use crate::stop::{Found, Watch};

/// A pair of brackets.
#[derive(Clone, Copy, Debug)]
pub enum Bracket {
    Round,
    Square,
    Curly,
}

/// What follows a number.
#[derive(Debug)]
pub enum Unit<'a> {
    Nothing,
    Percent,
    Name(Cow<'a, str>),
}

/// A token. Blocks and functions last until the `Close` that belongs to them, or until the end.
#[derive(Debug)]
pub enum Token<'a> {
    Space(&'a str),
    Comment(&'a str),
    Literal(&'a str),
    Ident(Cow<'a, str>),
    At(Cow<'a, str>),
    Hash(Cow<'a, str>, bool),
    /// The value, and whether its closing quote is there.
    Text(Cow<'a, str>, bool),
    /// The address, and whether its closing bracket is there.
    Url(Cow<'a, str>, bool),
    Range(u32, u32),
    Number(&'a str, Unit<'a>),
    Function(Cow<'a, str>),
    Open(Bracket),
    Close,
    /// The kind of an error and its message.
    Error(&'static str, &'static str),
}

/// A token and where it begins.
#[derive(Debug)]
pub struct Placed<'a> {
    pub line: usize,
    pub column: usize,
    pub token: Token<'a>,
}

/// Makes all line ends the same and replaces null characters.
pub fn clean(css: &str) -> Cow<'_, str> {
    if !css
        .bytes()
        .any(|byte| matches!(byte, b'\0' | b'\r' | b'\x0c'))
    {
        return Cow::Borrowed(css);
    }
    let css = css.replace('\0', "\u{fffd}").replace("\r\n", "\n");
    Cow::Owned(css.replace(['\r', '\x0c'], "\n"))
}

/// The tokens of a text that went through `clean`.
pub fn scan(css: &str, is_without_comments: bool) -> Found<Vec<Placed<'_>>> {
    let mut scanner = Scanner {
        css,
        bytes: css.as_bytes(),
        at: 0,
        line: 1,
        column: 1,
        start: 0,
        is_without_comments,
        found: Vec::with_capacity(css.len() / 16),
        closers: Vec::new(),
    };
    let mut watch = Watch::default();
    while let Some(byte) = scanner.byte(0) {
        watch.step()?;
        scanner.token(byte)?;
        scanner.advance();
    }
    Ok(scanner.found)
}

struct Scanner<'a> {
    css: &'a str,
    bytes: &'a [u8],
    at: usize,
    line: usize,
    column: usize,
    /// Where the current token begins.
    start: usize,
    is_without_comments: bool,
    found: Vec<Placed<'a>>,
    /// The brackets that close the open blocks.
    closers: Vec<u8>,
}

impl<'a> Scanner<'a> {
    fn byte(&self, ahead: usize) -> Option<u8> {
        self.bytes.get(self.at + ahead).copied()
    }

    fn starts_with(&self, text: &str) -> bool {
        self.bytes
            .get(self.at..)
            .is_some_and(|rest| rest.starts_with(text.as_bytes()))
    }

    fn slice(&self, start: usize, end: usize) -> &'a str {
        self.css.get(start..end).unwrap_or_default()
    }

    fn push(&mut self, token: Token<'a>) {
        self.found.push(Placed {
            line: self.line,
            column: self.column,
            token,
        });
    }

    /// Moves the line and the column to the end of the current token.
    fn advance(&mut self) {
        for &byte in self.bytes.get(self.start..self.at).unwrap_or_default() {
            if byte == b'\n' {
                self.line += 1;
                self.column = 1;
            } else if byte & 0xc0 != 0x80 {
                self.column += 1;
            }
        }
        self.start = self.at;
    }

    fn token(&mut self, byte: u8) -> Found<()> {
        match byte {
            b' ' | b'\n' | b'\t' => {
                self.skip_space();
                let space = self.slice(self.start, self.at);
                self.push(Token::Space(space));
            }
            b'U' | b'u' if self.is_range() => self.range(),
            b'-' if self.starts_with("-->") => self.literal(3),
            _ if self.is_ident_start(self.at) => self.word()?,
            b'0'..=b'9' | b'.' | b'+' | b'-' if self.number()? => {}
            b'@' | b'#' => self.marked(byte)?,
            b'{' => self.open(Bracket::Curly, b'}'),
            b'[' => self.open(Bracket::Square, b']'),
            b'(' => self.open(Bracket::Round, b')'),
            b'}' | b']' | b')' => self.close(byte),
            b'"' | b'\'' => self.quoted()?,
            b'/' if self.starts_with("/*") => self.comment(),
            b'<' if self.starts_with("<!--") => self.literal(4),
            b'|' if self.starts_with("||") => self.literal(2),
            b'~' | b'|' | b'^' | b'$' | b'*' if self.byte(1) == Some(b'=') => self.literal(2),
            _ => self.literal(1),
        }
        Ok(())
    }

    fn skip_space(&mut self) {
        while matches!(self.byte(0), Some(b' ' | b'\n' | b'\t')) {
            self.at += 1;
        }
    }

    fn literal(&mut self, length: usize) {
        let text = self.slice(self.at, self.at + length);
        self.at += length;
        self.push(Token::Literal(text));
    }

    fn open(&mut self, bracket: Bracket, closer: u8) {
        self.push(Token::Open(bracket));
        self.closers.push(closer);
        self.at += 1;
    }

    fn close(&mut self, byte: u8) {
        self.at += 1;
        if self.closers.last() == Some(&byte) {
            self.closers.pop();
            return self.push(Token::Close);
        }
        self.push(match byte {
            b'}' => Token::Error("}", "Unmatched }"),
            b']' => Token::Error("]", "Unmatched ]"),
            _ => Token::Error(")", "Unmatched )"),
        });
    }

    fn comment(&mut self) {
        let start = self.at + 2;
        let rest = self.slice(start, self.css.len());
        let (text, end) = match rest.find("*/") {
            Some(length) => (self.slice(start, start + length), start + length + 2),
            None => (rest, self.css.len()),
        };
        self.at = end;
        if !self.is_without_comments {
            self.push(Token::Comment(text));
        }
    }

    /// An identifier, a function or an address without quotes.
    fn word(&mut self) -> Found<()> {
        let name = self.ident()?;
        if self.byte(0) != Some(b'(') {
            self.push(Token::Ident(name));
            return Ok(());
        }
        self.at += 1;
        if name.eq_ignore_ascii_case("url") && !self.is_quote_next() {
            return self.url();
        }
        self.push(Token::Function(name));
        self.closers.push(b')');
        Ok(())
    }

    /// A number and its unit. Tells whether there is one.
    fn number(&mut self) -> Found<bool> {
        let Some(end) = self.number_end() else {
            return Ok(false);
        };
        let digits = self.slice(self.at, end);
        self.at = end;
        let unit = if end < self.bytes.len() && self.is_ident_start(end) {
            Unit::Name(self.ident()?)
        } else if self.byte(0) == Some(b'%') {
            self.at += 1;
            Unit::Percent
        } else {
            Unit::Nothing
        };
        self.push(Token::Number(digits, unit));
        Ok(true)
    }

    /// Where `[-+]?([0-9]*\.)?[0-9]+([eE][+-]?[0-9]+)?` ends.
    fn number_end(&self) -> Option<usize> {
        let digits = |mut at: usize| {
            while self.bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            at
        };
        let is =
            |at: usize, wanted: &[u8]| self.bytes.get(at).is_some_and(|byte| wanted.contains(byte));
        let start = self.at + usize::from(is(self.at, b"+-"));
        let mut end = digits(start);
        if is(end, b".") && digits(end + 1) > end + 1 {
            end = digits(end + 1);
        } else if end == start {
            return None;
        }
        if is(end, b"eE") {
            let exponent = end + 1 + usize::from(is(end + 1, b"+-"));
            if digits(exponent) > exponent {
                end = digits(exponent);
            }
        }
        Some(end)
    }

    /// What begins with `@` or `#`.
    fn marked(&mut self, mark: u8) -> Found<()> {
        let next = self.at + 1;
        let is_ident = next < self.bytes.len() && self.is_ident_start(next);
        if !is_ident && (mark == b'@' || !self.is_name(next)) {
            self.literal(1);
            return Ok(());
        }
        self.at = next;
        let name = self.ident()?;
        self.push(if mark == b'@' {
            Token::At(name)
        } else {
            Token::Hash(name, is_ident)
        });
        Ok(())
    }

    fn is_range(&self) -> bool {
        self.byte(1) == Some(b'+')
            && self
                .byte(2)
                .is_some_and(|byte| byte == b'?' || byte.is_ascii_hexdigit())
    }

    /// `_consume_unicode_range`.
    fn range(&mut self) {
        self.at += 2;
        let (mut start, length) = self.hex(6);
        let mut end = start;
        let mut marks = 0;
        while length + marks < 6 && self.byte(0) == Some(b'?') {
            self.at += 1;
            marks += 1;
            start *= 16;
            end = end * 16 + 15;
        }
        if marks == 0
            && self.byte(0) == Some(b'-')
            && self.byte(1).is_some_and(|byte| byte.is_ascii_hexdigit())
        {
            self.at += 1;
            end = self.hex(6).0;
        }
        self.push(Token::Range(start, end));
    }

    /// Reads a hexadecimal number. Gives it and how many digits it had.
    fn hex(&mut self, longest: usize) -> (u32, usize) {
        let (mut value, mut length) = (0, 0);
        while length < longest {
            let Some(digit) = self.byte(0).and_then(|byte| char::from(byte).to_digit(16)) else {
                break;
            };
            value = value * 16 + digit;
            length += 1;
            self.at += 1;
        }
        (value, length)
    }
}
