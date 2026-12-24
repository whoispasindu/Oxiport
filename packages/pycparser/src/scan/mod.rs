//! Splits C code into tokens. Whatever is wrong in the code is left to the original.

mod directives;
mod literals;

use crate::kind::Kind;
use crate::stop::{Found, Stop, Watch};
use crate::tree::Place;

/// A token and where it is.
#[derive(Clone, Copy, Debug)]
pub struct Token<'s> {
    pub kind: Kind,
    pub text: &'s str,
    pub place: Place,
}

/// Splits a text.
#[derive(Debug)]
pub struct Scanner<'s> {
    text: &'s str,
    is_c23: bool,
    is_ascii: bool,
    at: usize,
    /// A place in the text as bytes and as characters.
    counted: (usize, usize),
    pub tokens: Vec<Token<'s>>,
    /// The file names in the text. The file with the number 0 is the one that Python has named.
    pub files: Vec<&'s str>,
    pub line: i64,
    /// Where the line starts, in characters.
    pub line_start: usize,
}

impl<'s> Scanner<'s> {
    pub fn new(text: &'s str, is_c23: bool) -> Self {
        Self {
            text,
            is_c23,
            is_ascii: text.is_ascii(),
            at: 0,
            counted: (0, 0),
            tokens: Vec::with_capacity(text.len() / 4),
            files: Vec::new(),
            line: 1,
            line_start: 0,
        }
    }

    /// Splits the whole text.
    pub fn run(&mut self, watch: &mut Watch) -> Found<()> {
        while let Some(byte) = self.byte(self.at) {
            match byte {
                b' ' | b'\t' | b'\x0b' | b'\x0c' => self.at += 1,
                b'\n' => self.new_line(self.at + 1),
                b'#' => self.directive()?,
                _ => {
                    watch.step()?;
                    self.token(byte)?;
                }
            }
        }
        Ok(())
    }

    /// How many characters the text has, and one more if the last line is a directive.
    pub fn end(&mut self) -> usize {
        let extra = self.at.saturating_sub(self.text.len());
        self.characters(self.text.len()) + extra
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.text.as_bytes().get(at).copied()
    }

    fn rest(&self, at: usize) -> &'s [u8] {
        self.text.as_bytes().get(at..).unwrap_or_default()
    }

    /// How many characters there are before a byte. The bytes have to come in order.
    fn characters(&mut self, at: usize) -> usize {
        if self.is_ascii {
            return at;
        }
        let (byte, count) = self.counted;
        let count = count + self.text.get(byte..at).unwrap_or_default().chars().count();
        self.counted = (at, count);
        count
    }

    fn new_line(&mut self, at: usize) {
        self.line += 1;
        self.start_line(at);
    }

    fn start_line(&mut self, at: usize) {
        self.at = at;
        let extra = at.saturating_sub(self.text.len());
        self.line_start = self.characters(at - extra) + extra;
    }

    /// Adds the token up to `end`.
    fn push(&mut self, kind: Kind, end: usize) -> Found<()> {
        let place = Place {
            file: self.files.len(),
            line: self.line,
            column: self.characters(self.at) - self.line_start + 1,
        };
        let text = self.text.get(self.at..end).ok_or(Stop::NotMine)?;
        self.tokens.push(Token { kind, text, place });
        self.at = end;
        Ok(())
    }

    fn token(&mut self, first: u8) -> Found<()> {
        let is_after = |found: &[u8]| found.first().is_some_and(u8::is_ascii_digit);
        let (kind, length) = match first {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' => return self.word(),
            b'0'..=b'9' => literals::number(self.rest(self.at))?,
            b'.' if is_after(self.rest(self.at + 1)) => literals::number(self.rest(self.at))?,
            b'"' => (Kind::Text, literals::string(self.rest(self.at))?),
            b'\'' => match literals::characters(self.rest(self.at)) {
                Some((1, length)) => (Kind::Char, length),
                Some((_, length)) => (Kind::Int, length),
                None => return Err(Stop::NotMine),
            },
            b'/' if matches!(self.byte(self.at + 1), Some(b'/' | b'*')) => {
                return Err(Stop::NotMine);
            }
            b'[' if self.is_attribute() => return Err(Stop::NotMine),
            _ => Kind::of_operator(self.rest(self.at)).ok_or(Stop::NotMine)?,
        };
        self.push(kind, self.at + length)
    }

    /// Whether another bracket follows, perhaps after white space.
    fn is_attribute(&self) -> bool {
        let is_space = |byte: &&u8| matches!(byte, b' ' | b'\t'..=b'\r' | 0x1c..=0x1f);
        let next = self.rest(self.at + 1).iter().find(|byte| !is_space(byte));
        next.is_some_and(|byte| *byte == b'[' || !byte.is_ascii())
    }

    /// A name, a keyword, or a string or character with a prefix.
    fn word(&mut self) -> Found<()> {
        let is_part = |byte: &u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$');
        let rest = self.rest(self.at);
        let length = rest.iter().take_while(|byte| is_part(byte)).count();
        let word = self.text.get(self.at..self.at + length);
        let word = word.ok_or(Stop::NotMine)?;
        let next = self.at + length;
        if matches!(word, "L" | "u8" | "u" | "U") {
            match self.byte(next) {
                Some(b'"') => {
                    let more = literals::string(self.rest(next))?;
                    return self.push(Kind::Text, next + more);
                }
                Some(b'\'') => {
                    if let Some((1, more)) = literals::characters(self.rest(next)) {
                        return self.push(Kind::Char, next + more);
                    }
                }
                _ => {}
            }
        }
        self.push(Kind::of_word(word, self.is_c23), next)
    }
}
