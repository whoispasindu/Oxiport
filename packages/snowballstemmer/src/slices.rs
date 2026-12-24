//! Comparing and replacing parts of the text.

use crate::machine::{Bail, Machine, Step};

/// The most characters one word may make the text move before it is left to Python, where Ctrl+C works.
const MOST_COPIED: usize = 1 << 28;

/// One of the replacements of an `as_` table.
pub fn pick(table: &[&'static str], position: isize) -> Step<&'static str> {
    let index = usize::try_from(position).map_err(|_| Bail)?;
    table.get(index).copied().ok_or(Bail)
}

impl Machine {
    fn is_at(&self, start: isize, part: &str) -> bool {
        let Ok(start) = usize::try_from(start) else {
            return false;
        };
        let mut rest = self.text.iter().skip(start);
        part.chars()
            .all(|character| rest.next() == Some(&character))
    }

    pub fn eq_s(&mut self, part: &str) -> Step<bool> {
        if self.cursor < 0 || self.limit < 0 {
            return Err(Bail);
        }
        let length = part.chars().count() as isize;
        let end = self.limit.min(self.len());
        if self.cursor > end - length || !self.is_at(self.cursor, part) {
            return Ok(false);
        }
        self.cursor += length;
        Ok(true)
    }

    pub fn eq_s_b(&mut self, part: &str) -> Step<bool> {
        if self.cursor < 0 || self.limit_backward < 0 {
            return Err(Bail);
        }
        let length = part.chars().count() as isize;
        let start = self.cursor.min(self.len()) - length;
        if start < self.limit_backward || !self.is_at(start, part) {
            return Ok(false);
        }
        self.cursor -= length;
        Ok(true)
    }

    fn range(&self, start: isize, end: isize) -> Step<std::ops::Range<usize>> {
        if start < 0 || start > end || end > self.len() {
            return Err(Bail);
        }
        Ok(start as usize..end as usize)
    }

    fn replace(&mut self, start: isize, end: isize, part: &str) -> Step<isize> {
        let range = self.range(start, end)?;
        let adjustment = part.chars().count() as isize - (end - start);
        if !range.is_empty() || !part.is_empty() || (start != 0 && start != self.len()) {
            self.is_changed = true;
        }
        if adjustment != 0 {
            self.copied += self.text.len() - range.end;
        }
        if self.copied > MOST_COPIED {
            return Err(Bail);
        }
        self.text.splice(range, part.chars());
        self.limit += adjustment;
        if self.cursor >= end {
            self.cursor += adjustment;
        } else if self.cursor > start {
            self.cursor = start;
        }
        Ok(adjustment)
    }

    /// The range between `bra` and `ket`, if the assertions of the original hold.
    fn marked(&self) -> Step<std::ops::Range<usize>> {
        if self.ket > self.limit || self.limit > self.len() {
            return Err(Bail);
        }
        self.range(self.bra, self.ket)
    }

    pub fn slice_from(&mut self, part: &str) -> Step<()> {
        self.marked()?;
        self.replace(self.bra, self.ket, part)?;
        self.ket = self.bra + part.chars().count() as isize;
        Ok(())
    }

    pub fn insert(&mut self, start: isize, end: isize, part: &str) -> Step<()> {
        let adjustment = self.replace(start, end, part)?;
        if start <= self.bra {
            self.bra += adjustment;
        }
        if start <= self.ket {
            self.ket += adjustment;
        }
        Ok(())
    }

    pub fn slice_to(&self) -> Step<String> {
        let range = self.marked()?;
        Ok(self.text.get(range).ok_or(Bail)?.iter().collect())
    }
}
