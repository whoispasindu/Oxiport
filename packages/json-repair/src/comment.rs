//! Comments, which JSON does not have.

use crate::cursor::{Parser, Place};
use crate::stop::Outcome;
use crate::value::Value;

impl Parser {
    /// Goes on to the next character that is neither a space nor in a comment.
    pub fn skip_blanks(&mut self) {
        loop {
            self.skip_spaces();
            match (self.here(), self.at(1)) {
                (Some('#'), _) | (Some('/'), Some('/' | '*')) => self.skip_comment(),
                _ => return,
            }
        }
    }

    fn skip_comment(&mut self) {
        match (self.here(), self.at(1)) {
            (Some('#'), _) => {
                let mut ends = vec!['\n', '\r'];
                for (place, end) in [(Place::Array, ']'), (Place::Member, '}'), (Place::Key, ':')] {
                    ends.extend(self.is_inside(place).then_some(end));
                }
                self.skip_line_comment(&ends);
            }
            (Some('/'), Some('/')) => self.skip_line_comment(&['\n', '\r']),
            (Some('/'), Some('*')) => self.skip_block_comment(),
            (Some('/'), _) => self.index += 1,
            _ => {}
        }
    }

    fn skip_line_comment(&mut self, ends: &[char]) {
        let start = self.index;
        let rest = self.slice(start, self.end());
        let length = rest.iter().position(|letter| ends.contains(letter));
        self.index += length.unwrap_or(rest.len()).cast_signed();
        self.log_comment("line", start);
    }

    fn skip_block_comment(&mut self) {
        let start = self.index;
        let rest = self.slice(start, self.end());
        let mut pairs = rest.windows(2).skip(1);
        if let Some(length) = pairs.position(|pair| pair == ['*', '/']) {
            self.index += length.cast_signed() + 3;
        } else {
            self.index = self.end();
            self.log("Reached end-of-string while parsing block comment; unclosed block comment.");
        }
        self.log_comment("block", start);
    }

    fn log_comment(&mut self, kind: &str, start: isize) {
        self.work(self.index - start);
        if self.notes.is_some() {
            let comment: String = self.slice(start, self.index).iter().collect();
            self.log_with(|| format!("Found {kind} comment: {comment}, ignoring"));
        }
    }

    /// Skips comments, and reads the value after them if nothing is around them.
    pub fn read_comment(&mut self) -> Outcome<Value> {
        loop {
            self.skip_comment();
            if !self.context.is_empty() {
                return Ok(Value::nothing());
            }
            self.skip_spaces();
            if !matches!(self.here(), Some('#' | '/')) {
                return self.nest(2, Self::read_value);
            }
        }
    }
}
