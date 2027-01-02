//! Literal parts and expression boundaries in nested f-strings.

use super::{Cursor, Kind::*, Position, Scanner, Token, lex};
use crate::stop::{Found, Stop, Watch};

pub(super) struct Frame {
    pub quote: &'static str,
    pub depth: i64,
    pub spec: i64,
    pub previous: String,
    start: Position,
}

impl Frame {
    pub fn new(quote: &'static str) -> Self {
        Self {
            quote,
            depth: 0,
            spec: 0,
            previous: String::new(),
            start: (0, 0),
        }
    }

    pub fn expr(&self) -> bool {
        self.depth > self.spec
    }

    pub fn take(&mut self) -> Token {
        Token {
            kind: FString,
            pos: self.start,
            value: std::mem::take(&mut self.previous),
            prefix: String::new(),
        }
    }
}

fn named(text: &str, watch: &mut Watch) -> Found<usize> {
    let Some(name) = text.strip_prefix("\\N{") else {
        return Ok(0);
    };
    let mut word = false;
    for (i, b) in name.bytes().enumerate() {
        watch.step()?;
        match b {
            b'}' if word => return Ok(i.saturating_add(4)),
            b' ' if word => word = false,
            b'-' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => word = true,
            _ => break,
        }
    }
    Ok(0)
}

fn atom(text: &str, multi: bool, spec: bool, watch: &mut Watch) -> Found<usize> {
    let Some(c) = text.chars().next() else {
        return Ok(0);
    };
    match c {
        '{' | '}' if !spec && (text.starts_with("{{") || text.starts_with("}}")) => Ok(2),
        '{' | '}' => Ok(0),
        '\r' | '\n' if !multi => Ok(0),
        '\\' => {
            let tail = text.get(1..).ok_or(Stop::NotMine)?;
            let newline = lex::newline(tail);
            if !multi && newline > 0 {
                return Ok(newline.saturating_add(1));
            }
            if spec {
                return Ok(1);
            }
            match tail.chars().next() {
                Some('N') => named(text, watch),
                Some(next) => Ok(next.len_utf8().saturating_add(1)),
                None => Ok(0),
            }
        }
        _ => Ok(c.len_utf8()),
    }
}

impl Scanner {
    pub(super) fn bound<'a>(&mut self, text: &'a str, shorten: bool) -> Found<&'a str> {
        let mut result = text;
        for f in &self.strings {
            if let Some(end) = lex::end(
                if shorten { result } else { text },
                f.quote,
                false,
                &mut self.watch,
            )? {
                let n = end.saturating_sub(f.quote.len());
                if n < result.len() {
                    result = result.get(..n).ok_or(Stop::NotMine)?;
                }
            }
        }
        Ok(result)
    }

    fn literal(&mut self, c: &mut Cursor<'_>) -> Found<bool> {
        let top = self.strings.last().ok_or(Stop::NotMine)?;
        if top.expr() {
            return Ok(false);
        }
        let mut rest = c.rest;
        loop {
            self.watch.step()?;
            let n = atom(rest, top.quote.len() == 3, top.spec != 0, &mut self.watch)?;
            if n == 0 {
                break;
            }
            rest = rest.get(n..).ok_or(Stop::NotMine)?;
        }
        let n = c.rest.len().saturating_sub(rest.len());
        let text = self.bound(c.rest.get(..n).ok_or(Stop::NotMine)?, true)?;
        let top = self.strings.last_mut().ok_or(Stop::NotMine)?;
        if top.previous.is_empty() {
            top.start = c.pos;
        }
        top.previous.push_str(c.take(text.len())?);
        if text.ends_with(['\n', '\r']) {
            return Ok(c.rest.is_empty());
        }
        if top.previous.is_empty() {
            return Ok(false);
        }
        self.tokens.push(top.take());
        Ok(true)
    }

    pub(super) fn fstring(&mut self, c: &mut Cursor<'_>) -> Found<bool> {
        if self.literal(c)? {
            return Ok(true);
        }
        let trimmed = c
            .rest
            .trim_start_matches(|ch: char| ch.is_whitespace() || ('\x1c'..='\x1f').contains(&ch));
        for (index, f) in self.strings.iter().enumerate() {
            if trimmed.starts_with(f.quote) {
                if !f.previous.is_empty() {
                    return Err(Stop::NotMine);
                }
                self.prefix
                    .push_str(c.take(c.rest.len().saturating_sub(trimmed.len()))?);
                let pos = c.pos;
                let quote = c.take(f.quote.len())?;
                self.strings.truncate(index);
                self.emit(FEnd, quote, pos);
                return Ok(true);
            }
        }
        Ok(false)
    }
}
