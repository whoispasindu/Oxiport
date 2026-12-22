//! The part of a document that is still to be read.

use crate::chars::name_length;
use crate::read::scanner::Odd;

/// A place in a document.
pub struct Cursor<'a> {
    pub rest: &'a str,
}

impl<'a> Cursor<'a> {
    /// Moves on by this many bytes and returns them.
    pub fn take(&mut self, length: usize) -> Result<&'a str, Odd> {
        let (taken, rest) = self.rest.split_at_checked(length).ok_or(Odd)?;
        self.rest = rest;
        Ok(taken)
    }

    /// Moves past the mark if it comes next.
    pub fn eat(&mut self, mark: &str) -> bool {
        match self.rest.strip_prefix(mark) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// Moves past a mark that has to come next.
    pub fn expect(&mut self, mark: &str) -> Result<(), Odd> {
        if self.eat(mark) { Ok(()) } else { Err(Odd) }
    }

    /// Moves past the next mark and returns what comes before it.
    pub fn until(&mut self, mark: &str) -> Result<&'a str, Odd> {
        let (before, rest) = self.rest.split_once(mark).ok_or(Odd)?;
        self.rest = rest;
        Ok(before)
    }

    /// Moves past white space and tells whether there was any.
    pub fn space(&mut self) -> bool {
        let trimmed = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
        let any = trimmed.len() < self.rest.len();
        self.rest = trimmed;
        any
    }

    /// Reads a name.
    pub fn name(&mut self) -> Result<&'a str, Odd> {
        match name_length(self.rest) {
            0 => Err(Odd),
            length => self.take(length),
        }
    }

    /// Reads text in quotes and returns what is between them.
    pub fn quoted(&mut self) -> Result<&'a str, Odd> {
        let quote = match self.rest.as_bytes().first() {
            Some(b'"') => '"',
            Some(b'\'') => '\'',
            _ => return Err(Odd),
        };
        self.take(1)?;
        let length = self.rest.find(quote).ok_or(Odd)?;
        let value = self.take(length)?;
        self.take(1)?;
        Ok(value)
    }

    /// Reads the equals sign between a name and its value.
    pub fn equals(&mut self) -> Result<(), Odd> {
        self.space();
        self.expect("=")?;
        self.space();
        Ok(())
    }
}
