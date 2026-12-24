//! The tokens of an expression, as `lexer.py` finds them.

use pyo3::prelude::*;
use pyo3::types::{PyInt, PyString};

use crate::stop::{Step, Stop, Watch};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dot,
    Star,
    Rbracket,
    Comma,
    Colon,
    Current,
    Lparen,
    Rparen,
    Lbrace,
    Rbrace,
    Lbracket,
    Flatten,
    Filter,
    Unquoted,
    Quoted,
    Literal,
    Number,
    Pipe,
    Or,
    And,
    Expref,
    Lt,
    Lte,
    Gt,
    Gte,
    Ne,
    Not,
    Eq,
    Eof,
}

/// A token. Only names, numbers and literals have a value.
#[derive(Debug)]
pub struct Token<'py> {
    pub kind: Kind,
    pub value: Option<Bound<'py, PyAny>>,
}

struct Lexer<'a, 'py> {
    chars: Vec<char>,
    position: usize,
    loads: &'a Bound<'py, PyAny>,
    watch: Watch,
}

fn simple(first: char) -> Option<Kind> {
    Some(match first {
        '.' => Kind::Dot,
        '*' => Kind::Star,
        ']' => Kind::Rbracket,
        ',' => Kind::Comma,
        ':' => Kind::Colon,
        '@' => Kind::Current,
        '(' => Kind::Lparen,
        ')' => Kind::Rparen,
        '{' => Kind::Lbrace,
        '}' => Kind::Rbrace,
        _ => return None,
    })
}

/// Splits an expression. Anything that the original rejects or warns about is declined.
pub fn tokenize<'py>(
    py: Python<'py>,
    expression: &str,
    loads: &Bound<'py, PyAny>,
) -> Step<Vec<Token<'py>>> {
    let mut lexer = Lexer {
        chars: expression.chars().collect(),
        position: 0,
        loads,
        watch: Watch::default(),
    };
    if lexer.chars.is_empty() {
        return Err(Stop::Decline);
    }
    let mut tokens = Vec::new();
    while let Some(first) = lexer.current() {
        lexer.watch.step(py)?;
        if matches!(first, ' ' | '\t' | '\n' | '\r') {
            lexer.position += 1;
        } else {
            tokens.push(lexer.token(py, first)?);
        }
    }
    tokens.push(Token {
        kind: Kind::Eof,
        value: None,
    });
    Ok(tokens)
}

impl<'py> Lexer<'_, 'py> {
    fn current(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    /// Skips the current character, and also the next one if it is the expected one.
    fn pair(&mut self, expected: char, both: Kind, one: Kind) -> Kind {
        self.position += 1;
        if self.current() == Some(expected) {
            self.position += 1;
            both
        } else {
            one
        }
    }

    fn token(&mut self, py: Python<'py>, first: char) -> Step<Token<'py>> {
        if let Some(kind) = simple(first) {
            self.position += 1;
            return Ok(Token { kind, value: None });
        }
        let kind = match first {
            'a'..='z' | 'A'..='Z' | '_' => return Ok(self.identifier(py)),
            '0'..='9' | '-' => return self.number(py),
            '\'' | '`' | '"' => return self.quoted(py, first),
            '[' => match self.pair(']', Kind::Flatten, Kind::Lbracket) {
                Kind::Lbracket if self.current() == Some('?') => {
                    self.position += 1;
                    Kind::Filter
                }
                kind => kind,
            },
            '|' => self.pair('|', Kind::Or, Kind::Pipe),
            '&' => self.pair('&', Kind::And, Kind::Expref),
            '<' => self.pair('=', Kind::Lte, Kind::Lt),
            '>' => self.pair('=', Kind::Gte, Kind::Gt),
            '!' => self.pair('=', Kind::Ne, Kind::Not),
            '=' => match self.pair('=', Kind::Eq, Kind::Eof) {
                Kind::Eq => Kind::Eq,
                _ => return Err(Stop::Decline),
            },
            _ => return Err(Stop::Decline),
        };
        Ok(Token { kind, value: None })
    }

    fn take_while(&mut self, keep: fn(char) -> bool) -> String {
        let mut taken = String::new();
        while let Some(next) = self.current().filter(|&next| keep(next)) {
            taken.push(next);
            self.position += 1;
        }
        taken
    }

    fn identifier(&mut self, py: Python<'py>) -> Token<'py> {
        let name = self.take_while(|next| next.is_ascii_alphanumeric() || next == '_');
        Token {
            kind: Kind::Unquoted,
            value: Some(PyString::new(py, &name).into_any()),
        }
    }

    fn number(&mut self, py: Python<'py>) -> Step<Token<'py>> {
        let mut digits = String::new();
        if self.current() == Some('-') {
            digits.push('-');
            self.position += 1;
        }
        digits.push_str(&self.take_while(|next| next.is_ascii_digit()));
        if digits == "-" {
            return Err(Stop::Decline);
        }
        let value = match digits.parse::<i64>() {
            Ok(small) => small.into_pyobject(py).map_err(PyErr::from)?.into_any(),
            Err(_) => py.get_type::<PyInt>().call1((digits,))?,
        };
        Ok(Token {
            kind: Kind::Number,
            value: Some(value),
        })
    }

    /// Reads up to the closing mark. A backslash keeps the character after it.
    fn until(&mut self, delimiter: char) -> Step<String> {
        let mut taken = String::new();
        self.position += 1;
        loop {
            let next = self.current().ok_or(Stop::Decline)?;
            if next == delimiter {
                break;
            }
            if next == '\\' {
                taken.push('\\');
                self.position += 1;
            }
            taken.push(self.current().ok_or(Stop::Decline)?);
            self.position += 1;
        }
        self.position += 1;
        Ok(taken)
    }

    fn quoted(&mut self, py: Python<'py>, delimiter: char) -> Step<Token<'py>> {
        let text = self.until(delimiter)?;
        let (kind, value) = match delimiter {
            '\'' => {
                let plain = text.replace("\\'", "'");
                (Kind::Literal, PyString::new(py, &plain).into_any())
            }
            '`' => (
                Kind::Literal,
                self.loads.call1((text.replace("\\`", "`"),))?,
            ),
            _ => (Kind::Quoted, self.loads.call1((format!("\"{text}\""),))?),
        };
        Ok(Token {
            kind,
            value: Some(value),
        })
    }
}
