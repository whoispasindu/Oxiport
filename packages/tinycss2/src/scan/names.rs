//! Identifiers, strings and escapes.

use std::borrow::Cow;

use super::{Scanner, Token};
use crate::stop::{Found, Stop};

/// Text that stays a part of the source as long as there is no escape in it.
#[derive(Default)]
pub(super) struct Pieces {
    done: String,
    is_changed: bool,
}

impl Pieces {
    pub(super) fn add(&mut self, text: &str) {
        self.is_changed = true;
        self.done.push_str(text);
    }

    pub(super) fn add_char(&mut self, character: char) {
        self.done.push(character);
    }

    pub(super) fn end(mut self, last: &str) -> Cow<'_, str> {
        if self.is_changed {
            self.done.push_str(last);
            Cow::Owned(self.done)
        } else {
            Cow::Borrowed(last)
        }
    }
}

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

impl<'a> Scanner<'a> {
    /// Whether the character can be a part of a name, or begins a valid escape.
    pub(super) fn is_name(&self, at: usize) -> bool {
        self.bytes.get(at).is_some_and(|&byte| {
            is_name_start(byte)
                || byte.is_ascii_digit()
                || byte == b'-'
                || (byte == b'\\' && self.is_escape(at))
        })
    }

    /// Whether the backslash here begins a valid escape.
    pub(super) fn is_escape(&self, at: usize) -> bool {
        self.bytes.get(at + 1) != Some(&b'\n')
    }

    /// `_is_ident_start`.
    pub(super) fn is_ident_start(&self, at: usize) -> bool {
        match self.bytes.get(at) {
            Some(b'-') => match self.bytes.get(at + 1) {
                Some(b'\\') => self.is_escape(at + 1),
                Some(&byte) => is_name_start(byte) || byte == b'-',
                None => false,
            },
            Some(b'\\') => self.is_escape(at),
            Some(&byte) => is_name_start(byte),
            None => false,
        }
    }

    /// `_consume_ident`.
    pub(super) fn ident(&mut self) -> Found<Cow<'a, str>> {
        let mut pieces = Pieces::default();
        let mut start = self.at;
        while self.is_name(self.at) {
            if self.byte(0) == Some(b'\\') {
                pieces.add(self.slice(start, self.at));
                self.at += 1;
                pieces.add_char(self.escape()?);
                start = self.at;
            } else {
                self.at += 1;
            }
        }
        Ok(pieces.end(self.slice(start, self.at)))
    }

    /// `_consume_escape`. Half of a surrogate pair is for the original, because Rust has no such characters.
    pub(super) fn escape(&mut self) -> Found<char> {
        let (code, length) = self.hex(6);
        if length > 0 {
            if matches!(self.byte(0), Some(b' ' | b'\n' | b'\t')) {
                self.at += 1;
            }
            return match code {
                0xd800..=0xdfff => Err(Stop::NotMine),
                0 => Ok('\u{fffd}'),
                _ => Ok(char::from_u32(code).unwrap_or('\u{fffd}')),
            };
        }
        let rest = self.slice(self.at, self.css.len());
        let character = rest.chars().next();
        self.at += character.map_or(0, char::len_utf8);
        Ok(character.unwrap_or('\u{fffd}'))
    }

    /// `_consume_quoted_string`.
    pub(super) fn quoted(&mut self) -> Found<()> {
        let quote = self.byte(0);
        self.at += 1;
        let mut pieces = Pieces::default();
        let mut start = self.at;
        while let Some(byte) = self.byte(0) {
            if Some(byte) == quote {
                let text = pieces.end(self.slice(start, self.at));
                self.at += 1;
                self.push(Token::Text(text, true));
                return Ok(());
            }
            match byte {
                b'\\' => {
                    pieces.add(self.slice(start, self.at));
                    self.at += 1;
                    match self.byte(0) {
                        Some(b'\n') => self.at += 1,
                        Some(_) => pieces.add_char(self.escape()?),
                        None => {}
                    }
                    start = self.at;
                }
                b'\n' => {
                    self.push(Token::Error("bad-string", "Bad string token"));
                    return Ok(());
                }
                _ => self.at += 1,
            }
        }
        let text = pieces.end(self.slice(start, self.at));
        self.push(Token::Text(text, false));
        self.push(Token::Error("eof-in-string", "EOF in string"));
        Ok(())
    }
}
