//! Sets of characters and the methods that move the cursor over them.

use crate::machine::{Machine, Step};

/// A set of characters: a bit for each ASCII one, and the others in order.
pub struct Grouping {
    ascii: u128,
    others: &'static [char],
}

impl Grouping {
    pub const fn new(ascii: u128, others: &'static [char]) -> Self {
        Self { ascii, others }
    }

    fn contains(&self, character: char) -> bool {
        match u32::from(character) {
            code @ 0..128 => self.ascii & (1 << code) != 0,
            _ => self.others.binary_search(&character).is_ok(),
        }
    }
}

impl Machine {
    /// Steps over the next character if its membership is the wanted one.
    fn forward(&mut self, set: &Grouping, wanted: bool) -> Step<bool> {
        if self.cursor >= self.limit || set.contains(self.char_at(self.cursor)?) != wanted {
            return Ok(false);
        }
        self.cursor += 1;
        Ok(true)
    }

    fn backward(&mut self, set: &Grouping, wanted: bool) -> Step<bool> {
        if self.cursor <= self.limit_backward
            || set.contains(self.char_at(self.cursor - 1)?) != wanted
        {
            return Ok(false);
        }
        self.cursor -= 1;
        Ok(true)
    }

    pub fn in_grouping(&mut self, set: &Grouping) -> Step<bool> {
        self.forward(set, true)
    }

    pub fn out_grouping(&mut self, set: &Grouping) -> Step<bool> {
        self.forward(set, false)
    }

    pub fn in_grouping_b(&mut self, set: &Grouping) -> Step<bool> {
        self.backward(set, true)
    }

    pub fn out_grouping_b(&mut self, set: &Grouping) -> Step<bool> {
        self.backward(set, false)
    }

    pub fn go_in_grouping(&mut self, set: &Grouping) -> Step<bool> {
        while self.cursor < self.limit {
            if !self.forward(set, true)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn go_out_grouping(&mut self, set: &Grouping) -> Step<bool> {
        while self.cursor < self.limit {
            if !self.forward(set, false)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn go_in_grouping_b(&mut self, set: &Grouping) -> Step<bool> {
        while self.cursor > self.limit_backward {
            if !self.backward(set, true)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn go_out_grouping_b(&mut self, set: &Grouping) -> Step<bool> {
        while self.cursor > self.limit_backward {
            if !self.backward(set, false)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
