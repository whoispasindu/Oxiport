//! Addresses without quotes.

use super::names::Pieces;
use super::{Scanner, Token};
use crate::stop::Found;

impl Scanner<'_> {
    /// Whether a string follows, maybe after white space.
    pub(super) fn is_quote_next(&self) -> bool {
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        let next = rest
            .iter()
            .find(|byte| !matches!(byte, b' ' | b'\n' | b'\t'));
        matches!(next, Some(b'"' | b'\''))
    }

    /// `_consume_url`.
    pub(super) fn url(&mut self) -> Found<()> {
        self.skip_space();
        let mut pieces = Pieces::default();
        let mut start = self.at;
        while let Some(byte) = self.byte(0) {
            match byte {
                b')' | b' ' | b'\n' | b'\t' => break,
                b'\\' if self.is_escape(self.at) => {
                    pieces.add(self.slice(start, self.at));
                    self.at += 1;
                    pieces.add_char(self.escape()?);
                    start = self.at;
                }
                b'"' | b'\'' | b'(' | 0..=8 | 0x0b | 0x0e..=0x1f | 0x7f => {
                    self.at += 1;
                    self.bad_url();
                    return Ok(());
                }
                _ => self.at += 1,
            }
        }
        let address = pieces.end(self.slice(start, self.at));
        self.skip_space();
        match self.byte(0) {
            Some(b')') => {
                self.at += 1;
                self.push(Token::Url(address, true));
            }
            Some(_) => self.bad_url(),
            None => {
                self.push(Token::Url(address, false));
                self.push(Token::Error("eof-in-url", "EOF in URL"));
            }
        }
        Ok(())
    }

    /// Skips the rest of an address that is not valid.
    fn bad_url(&mut self) {
        while let Some(byte) = self.byte(0) {
            self.at += 1;
            if byte == b')' {
                break;
            }
            if byte == b'\\' && self.byte(0) == Some(b')') {
                self.at += 1;
            }
        }
        self.push(Token::Error("bad-url", "bad URL token"));
    }
}
