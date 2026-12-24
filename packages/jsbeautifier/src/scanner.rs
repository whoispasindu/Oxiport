//! `core/inputscanner.py`: the text and the position in it.

use crate::chars::is_newline;
use crate::stop::Ticks;

#[derive(Debug)]
pub struct Scanner {
    text: Vec<char>,
    pub pos: usize,
}

impl Scanner {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.chars().collect(),
            pos: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn has_next(&self) -> bool {
        self.pos < self.text.len()
    }

    pub fn get(&self, index: usize) -> Option<char> {
        self.text.get(index).copied()
    }

    pub fn peek(&self, ahead: usize) -> Option<char> {
        self.get(self.pos + ahead)
    }

    pub fn next(&mut self) -> Option<char> {
        let letter = self.peek(0);
        if letter.is_some() {
            self.pos += 1;
        }
        letter
    }

    pub fn starts_at(&self, index: usize, literal: &str) -> bool {
        literal
            .chars()
            .enumerate()
            .all(|(offset, letter)| self.get(index + offset) == Some(letter))
    }

    pub fn starts(&self, literal: &str) -> bool {
        self.starts_at(self.pos, literal)
    }

    /// The text from the position up to `end`, which becomes the position.
    pub fn take_to(&mut self, end: usize) -> String {
        let end = end.clamp(self.pos, self.text.len());
        let found = self.text.get(self.pos..end).unwrap_or_default();
        let found = found.iter().collect();
        self.pos = end;
        found
    }

    /// The first index from `from` on where `test` is true, or the length of the text.
    pub fn find(&self, from: usize, mut test: impl FnMut(usize, char) -> bool) -> usize {
        let rest = self.text.get(from..).unwrap_or_default();
        let found = rest
            .iter()
            .enumerate()
            .position(|(offset, &letter)| test(from + offset, letter));
        found.map_or(self.text.len(), |offset| from + offset)
    }

    /// `readUntil` for a literal pattern. `after` also takes the literal.
    pub fn read_until(&mut self, literal: &str, after: bool) -> String {
        let start = self.find(self.pos, |index, _| self.starts_at(index, literal));
        let past = if after { literal.chars().count() } else { 0 };
        self.take_to(start + past)
    }

    /// `[^%]%>`, the end of an ERB tag.
    pub fn read_erb_end(&mut self) -> String {
        let start = self.find(self.pos, |index, letter| {
            letter != '%' && self.starts_at(index + 1, "%>")
        });
        self.take_to(start + 3)
    }

    /// The rest of a line with its line break.
    pub fn read_line(&mut self) -> String {
        let mut end = self.find(self.pos, |_, letter| is_newline(letter));
        end += if self.starts_at(end, "\r\n") { 2 } else { 1 };
        self.take_to(end)
    }

    /// The number of characters that reading took, for `Ticks`.
    pub fn count(&self, ticks: &mut Ticks, from: usize) -> crate::stop::Step {
        ticks.add(self.pos.saturating_sub(from))
    }
}
