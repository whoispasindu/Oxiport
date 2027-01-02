//! Scan the source once, keeping comments in the token chain.

use crate::stop::{Found, Stop::NotMine, Watch};
use crate::token::{Limits, Token};

pub struct Lexer<'a> {
    pub rest: &'a str,
    byte: usize,
    pos: usize,
    line: usize,
    column: usize,
    pub watch: Watch,
}

pub fn scan(body: &str, mut limits: Limits) -> Found<Vec<Token>> {
    if body.len() > limits.length && body.chars().count() > limits.length {
        return Err(NotMine);
    }
    let mut lexer = Lexer {
        rest: body,
        byte: 0,
        pos: 0,
        line: 1,
        column: 1,
        watch: Watch::default(),
    };
    let mut tokens = vec![Token {
        kind: "<SOF>",
        ..Token::default()
    }];
    loop {
        lexer.ignored()?;
        let mut token = Token {
            start: lexer.pos,
            column: lexer.column,
            line: lexer.line,
            ..Token::default()
        };
        let start = lexer.byte;
        token.kind = lexer.read(&mut token.value)?;
        token.end = lexer.pos;
        token.bytes = start..lexer.byte;
        if token.kind == "<EOF>" {
            tokens.push(token);
            return Ok(tokens);
        }
        limits.total = limits.total.checked_sub(1).ok_or(NotMine)?;
        let budget = if token.kind == "Comment" {
            &mut limits.comments
        } else {
            &mut limits.lexical
        };
        *budget = budget.checked_sub(1).ok_or(NotMine)?;
        tokens.push(token);
    }
}

impl Lexer<'_> {
    pub fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    pub fn take(&mut self) -> Found<char> {
        self.watch.step()?;
        let mut chars = self.rest.chars();
        let c = chars.next().ok_or(NotMine)?;
        self.rest = chars.as_str();
        self.byte = self.byte.saturating_add(c.len_utf8());
        self.pos = self.pos.saturating_add(1);
        self.column = self.column.saturating_add(1);
        Ok(c)
    }

    pub fn newline(&mut self) -> Found<()> {
        if self.take()? == '\r' && self.peek() == Some('\n') {
            self.take()?;
        }
        self.line = self.line.saturating_add(1);
        self.column = 1;
        Ok(())
    }

    fn ignored(&mut self) -> Found<()> {
        loop {
            match self.peek() {
                Some(' ' | '\t' | ',' | '\u{feff}') => {
                    self.take()?;
                }
                Some('\r' | '\n') => self.newline()?,
                _ => return Ok(()),
            }
        }
    }

    fn read(&mut self, value: &mut Option<String>) -> Found<&'static str> {
        let Some(c) = self.peek() else {
            return Ok("<EOF>");
        };
        if c == '"' {
            let block = self.rest.starts_with("\"\"\"");
            *value = Some(if block { self.block()? } else { self.quoted()? });
            return Ok(if block { "BlockString" } else { "String" });
        }
        if let Some(kind) = punctuator(c) {
            self.take()?;
            return Ok(kind);
        }
        if self.rest.starts_with("...") {
            for _ in 0..3 {
                self.take()?;
            }
            return Ok("...");
        }
        if c == '#' {
            self.take()?;
        }
        let start = self.rest;
        let kind = match c {
            '#' => {
                while !matches!(self.peek(), None | Some('\r' | '\n')) {
                    self.take()?;
                }
                "Comment"
            }
            '-' | '0'..='9' => self.number()?,
            _ if name_start(c) => {
                while self
                    .peek()
                    .is_some_and(|ch| name_start(ch) || ch.is_ascii_digit())
                {
                    self.take()?;
                }
                "Name"
            }
            _ => return Err(NotMine),
        };
        let len = start.len().saturating_sub(self.rest.len());
        *value = Some(start.get(..len).ok_or(NotMine)?.to_owned());
        Ok(kind)
    }

    fn digits(&mut self) -> Found<()> {
        if !self.take()?.is_ascii_digit() {
            return Err(NotMine);
        }
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.take()?;
        }
        Ok(())
    }

    fn number(&mut self) -> Found<&'static str> {
        if self.peek() == Some('-') {
            self.take()?;
        }
        if self.peek() == Some('0') {
            self.take()?;
            if self.peek().is_some_and(|c| c.is_ascii_digit()) {
                return Err(NotMine);
            }
        } else {
            self.digits()?;
        }
        let mut kind = "Int";
        if self.peek() == Some('.') {
            self.take()?;
            self.digits()?;
            kind = "Float";
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.take()?;
            if matches!(self.peek(), Some('+' | '-')) {
                self.take()?;
            }
            self.digits()?;
            kind = "Float";
        }
        if self.peek().is_some_and(|c| c == '.' || name_start(c)) {
            return Err(NotMine);
        }
        Ok(kind)
    }
}

fn name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn punctuator(c: char) -> Option<&'static str> {
    Some(match c {
        '!' => "!",
        '$' => "$",
        '&' => "&",
        '(' => "(",
        ')' => ")",
        ':' => ":",
        '=' => "=",
        '@' => "@",
        '[' => "[",
        ']' => "]",
        '{' => "{",
        '}' => "}",
        '|' => "|",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions() -> Found<()> {
        let tokens = scan("#😀\r\n\"\"\"x\r  y\"\"\" a", Limits::default())?;
        let name = tokens.get(3).ok_or(NotMine)?;
        assert_eq!((name.line, name.column, name.start), (3, 8, 16));
        Ok(())
    }

    #[test]
    fn bad_numbers() {
        for input in ["01", "1..", "-.2", "1e-", "13_a", "2E3f"] {
            assert!(scan(input, Limits::default()).is_err());
        }
    }
}
