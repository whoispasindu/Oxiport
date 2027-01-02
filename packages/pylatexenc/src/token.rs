//! Scans one token without copying the unconsumed input.

use std::sync::Arc;

use crate::context::{Context, Special};
use crate::letters::Letters;
use crate::stop::{Found, Stop, Watch};
use crate::text::Text;
use crate::tree::Math;

#[derive(Debug)]
pub enum Kind<'a> {
    Char,
    Open(char),
    Close(char),
    Comment(&'a str, &'a str),
    Macro(&'a str, &'a str),
    Begin(&'a str),
    End(&'a str),
    Math(Math),
    Special(Arc<Special>),
    Eof,
}

#[derive(Debug)]
pub struct Token<'a> {
    pub start: usize,
    pub end: usize,
    pub kind: Kind<'a>,
}

#[derive(Debug)]
pub struct Lexer<'a, 'text> {
    pub text: &'text Text<'a>,
    pub watch: Watch,
    letters: Letters,
}

impl<'a, 'text> Lexer<'a, 'text> {
    pub fn new(text: &'text Text<'a>) -> Self {
        Self {
            text,
            watch: Watch::default(),
            letters: Letters::default(),
        }
    }

    pub fn space_at(&mut self, at: usize) -> Found<bool> {
        match self.text.at(at) {
            Some(ch) => Ok(self.letters.get(ch)?.space),
            None => Ok(false),
        }
    }

    pub fn scan(
        &mut self,
        pos: usize,
        context: &Context<'a>,
        dollar: bool,
        square: bool,
        env: bool,
    ) -> Found<Token<'a>> {
        self.watch.step()?;
        let (start, paragraph) = self.spaces(pos, true)?;
        if paragraph {
            return Ok(Token {
                start,
                end: start.saturating_add(2),
                kind: Kind::Char,
            });
        }
        let Some(ch) = self.text.at(start) else {
            return Ok(Token {
                start,
                end: start,
                kind: Kind::Eof,
            });
        };
        let next = start.saturating_add(1);
        let (end, kind) = match ch {
            '\\' if self.text.at(next).is_none() => (pos, Kind::Eof),
            '\\' => self.control(next, env)?,
            '%' => self.comment(next)?,
            '{' | '[' if ch == '{' || square => (next, Kind::Open(ch)),
            '}' | ']' if ch == '}' || square => (next, Kind::Close(ch)),
            '$' if !dollar && self.text.at(next) == Some('$') => {
                (next.saturating_add(1), Kind::Math(Math::Dollars))
            }
            '$' => (next, Kind::Math(Math::Dollar)),
            _ => match context.special(self.text, start, ch, &mut self.watch)? {
                Some(spec) => (
                    start.checked_add(spec.len).ok_or(Stop::NotMine)?,
                    Kind::Special(spec),
                ),
                None => (next, Kind::Char),
            },
        };
        let start = if matches!(kind, Kind::Eof) {
            pos
        } else {
            start
        };
        Ok(Token { start, end, kind })
    }

    fn spaces(&mut self, mut at: usize, paragraphs: bool) -> Found<(usize, bool)> {
        let mut newline = false;
        while let Some(ch) = self.text.at(at) {
            self.watch.step()?;
            if !self.letters.get(ch)?.space {
                break;
            }
            if paragraphs && newline && ch == '\n' {
                return Ok((at.saturating_sub(1), true));
            }
            newline = ch == '\n';
            at = at.saturating_add(1);
        }
        Ok((at, false))
    }

    fn control(&mut self, start: usize, env: bool) -> Found<(usize, Kind<'a>)> {
        let first = self.text.at(start).ok_or(Stop::NotMine)?;
        let mut end = start.saturating_add(1);
        let alpha = self.letters.get(first)?.alpha;
        if alpha {
            while let Some(ch) = self.text.at(end) {
                self.watch.step()?;
                if !self.letters.get(ch)?.alpha {
                    break;
                }
                end = end.saturating_add(1);
            }
        }
        let name = self.text.slice(start, end).ok_or(Stop::NotMine)?;
        match name {
            "(" => return Ok((end, Kind::Math(Math::Paren))),
            ")" => return Ok((end, Kind::Math(Math::EndParen))),
            "[" => return Ok((end, Kind::Math(Math::Bracket))),
            "]" => return Ok((end, Kind::Math(Math::EndBracket))),
            "begin" | "end" if env => return self.environment(end, name == "begin"),
            _ => {}
        }
        let post = if alpha {
            self.spaces(end, true)?.0
        } else {
            end
        };
        let space = self.text.slice(end, post).ok_or(Stop::NotMine)?;
        Ok((post, Kind::Macro(name, space)))
    }

    fn environment(&mut self, at: usize, begin: bool) -> Found<(usize, Kind<'a>)> {
        let (brace, _) = self.spaces(at, false)?;
        if self.text.at(brace) != Some('{') {
            return Err(Stop::NotMine);
        }
        let start = brace.saturating_add(1);
        let mut end = start;
        while let Some(ch) = self.text.at(end) {
            self.watch.step()?;
            if !matches!(ch, '*' | ' ' | '.' | '-') && !self.letters.get(ch)?.word {
                break;
            }
            end = end.saturating_add(1);
        }
        if end == start || self.text.at(end) != Some('}') {
            return Err(Stop::NotMine);
        }
        let name = self.text.slice(start, end).ok_or(Stop::NotMine)?;
        Ok((
            end.saturating_add(1),
            if begin {
                Kind::Begin(name)
            } else {
                Kind::End(name)
            },
        ))
    }

    fn comment(&mut self, start: usize) -> Found<(usize, Kind<'a>)> {
        let mut end = start;
        let mut post = start;
        while let Some(ch) = self.text.at(end) {
            self.watch.step()?;
            if matches!(ch, '\r' | '\n') {
                let next = end.saturating_add(1);
                post = if matches!(self.text.at(next), Some('\r' | '\n')) {
                    end
                } else {
                    self.spaces(next, false)?.0
                };
                break;
            }
            end = end.saturating_add(1);
            post = end;
        }
        let value = self.text.slice(start, end).ok_or(Stop::NotMine)?;
        let space = self.text.slice(end, post).ok_or(Stop::NotMine)?;
        Ok((post, Kind::Comment(value, space)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_line_breaks() -> Found<()> {
        for (source, value, space, end) in [
            ("%x\r\n", "x", "", 2),
            ("%x\n\r", "x", "", 2),
            ("%x\r \n\t", "x", "\r \n\t", 6),
            ("%x", "x", "", 2),
        ] {
            let text = Text::new(source)?;
            let (actual, kind) = Lexer::new(&text).comment(1)?;
            assert_eq!(actual, end);
            assert!(matches!(kind, Kind::Comment(a, b) if a == value && b == space));
        }
        Ok(())
    }
}
