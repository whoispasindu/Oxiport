//! Indentation, logical lines and ordinary strings.

use super::{Cursor, Kind::*, Scanner, Token, fstring::Frame, lex, unicode};
use crate::stop::{Found, Stop};

fn breaks(value: &str) -> bool {
    matches!(
        value,
        "import"
            | "class"
            | "def"
            | "try"
            | "except"
            | "finally"
            | "while"
            | "with"
            | "return"
            | "continue"
            | "break"
            | "del"
            | "pass"
            | "global"
            | "assert"
            | "nonlocal"
    )
}

impl Scanner {
    pub fn line(&mut self, text: &str, row: i64, col: usize) -> Found<usize> {
        let mut c = Cursor {
            rest: text,
            pos: (row, col),
            leading: col == 0,
        };
        if let Some((q, mut token)) = self.continued.take() {
            if let Some(n) = lex::end(text, q, false, &mut self.watch)? {
                token.value.push_str(c.take(n)?);
                self.tokens.push(token);
                c.leading = false;
            } else {
                token.value.push_str(text);
                self.continued = Some((q, token));
                return Ok(text.chars().count());
            }
        }
        while !c.rest.is_empty() {
            self.watch.step()?;
            if self.tokens.len() >= 1_000_000 {
                return Err(Stop::NotMine);
            }
            if !self.strings.is_empty() && self.fstring(&mut c)? {
                c.leading = false;
                continue;
            }
            let input = self.bound(c.rest, false)?;
            let trimmed = input.trim_start_matches([' ', '\t', '\x0c']);
            let ws = c.take(input.len().saturating_sub(trimmed.len()))?;
            self.prefix.push_str(ws);
            if trimmed.is_empty() {
                if self.prefix.is_empty() {
                    return Err(Stop::NotMine);
                }
                break;
            }
            if !self.next(&mut c, trimmed)? {
                break;
            }
            c.leading = false;
        }
        Ok(c.pos.1.saturating_add(c.rest.chars().count()))
    }

    fn next(&mut self, c: &mut Cursor<'_>, input: &str) -> Found<bool> {
        let (kind, mut size) = lex::scan(input, self.walrus, &mut self.watch)?;
        let pos = c.pos;
        if self.fresh
            && !matches!(kind, Newline | Comment)
            && !(kind == Op && input.starts_with('\\'))
        {
            self.indent(pos)?;
        }
        let value = input.get(..size).ok_or(Stop::NotMine)?;
        match kind {
            Comment if self.strings.last().is_some_and(Frame::expr) => {
                self.emit(Error, c.take(1)?, pos);
                return Ok(true);
            }
            Comment => self.prefix.push_str(c.take(size)?),
            Newline => self.newline(c.take(size)?, pos),
            Str => return self.string(c, value),
            Op if value.starts_with('\\') && value == c.rest => self.prefix.push_str(c.take(size)?),
            _ => {
                if kind == Name && breaks(value) && (self.level > 0 || !self.strings.is_empty()) {
                    self.strings.clear();
                    self.level = 0;
                    if c.leading {
                        self.dedent(pos)?;
                    }
                }
                if kind == FStart {
                    let (q, _, _) = lex::quote(value).ok_or(Stop::NotMine)?;
                    if self.strings.len() >= 128 {
                        return Err(Stop::NotMine);
                    }
                    self.strings.push(Frame::new(q));
                }
                if kind == Op && self.operator(value) {
                    size = 1;
                }
                let mut token = Token::empty(kind, pos);
                token.prefix = std::mem::take(&mut self.prefix);
                token.value = c.take(size)?.to_owned();
                if kind == Name && !token.value.is_ascii() {
                    unicode::split(token, &mut self.tokens, &mut self.watch)?;
                } else {
                    self.tokens.push(token);
                }
            }
        }
        Ok(true)
    }

    fn string(&mut self, c: &mut Cursor<'_>, value: &str) -> Found<bool> {
        let (q, _, _) = lex::quote(value).ok_or(Stop::NotMine)?;
        let pos = c.pos;
        let mut n = Some(value.len());
        if q.len() == 3 {
            let tail = c.rest.get(value.len()..).ok_or(Stop::NotMine)?;
            n = lex::end(tail, q, false, &mut self.watch)?.map(|i| i.saturating_add(value.len()));
        } else if value.ends_with(['\n', '\r']) {
            n = None;
        }
        if let Some(size) = n {
            self.emit(Str, c.take(size)?, pos);
            Ok(true)
        } else {
            let mut token = Token::empty(Str, pos);
            token.value = c.rest.to_owned();
            token.prefix = std::mem::take(&mut self.prefix);
            self.continued = Some((q, token));
            Ok(false)
        }
    }

    fn newline(&mut self, value: &str, pos: super::Position) {
        if self.strings.iter().any(|f| f.quote.len() == 1) {
            self.strings.clear();
        }
        if !self.fresh && self.level == 0 && self.strings.is_empty() {
            self.emit(Newline, value, pos);
        } else {
            self.prefix.push_str(value);
        }
        self.fresh = true;
    }

    pub(super) fn emit(&mut self, kind: super::Kind, value: &str, pos: super::Position) {
        self.tokens.push(Token {
            kind,
            value: value.to_owned(),
            pos,
            prefix: std::mem::take(&mut self.prefix),
        });
    }

    fn operator(&mut self, value: &str) -> bool {
        let top = self.strings.last_mut();
        match value {
            "(" | "[" | "{" => {
                if let Some(f) = top {
                    f.depth = f.depth.saturating_add(1);
                } else {
                    self.level = self.level.saturating_add(1);
                }
            }
            ")" | "]" | "}" => {
                if let Some(f) = top {
                    f.depth = f.depth.saturating_sub(1);
                    if f.depth == 0 {
                        f.spec = 0;
                    }
                } else {
                    self.level = self.level.saturating_sub(1);
                }
            }
            ":" | ":=" => {
                if let Some(f) = top
                    && f.depth.saturating_sub(f.spec) == 1
                {
                    f.spec = f.spec.saturating_add(1);
                    return true;
                }
            }
            _ => (),
        }
        false
    }
}
