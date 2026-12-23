//! The search for one of many strings, step for step as `find_among` does it.

use crate::machine::{Bail, Machine, Step};

type Condition = fn(&mut Machine) -> Step<bool>;

/// One entry of a table, as `Among` in Python.
pub struct Among {
    text: &'static str,
    length: isize,
    shorter: isize,
    result: isize,
    condition: Option<Condition>,
}

impl Among {
    pub const fn new(text: &'static str, length: isize, shorter: isize, result: isize) -> Self {
        Self {
            text,
            length,
            shorter,
            result,
            condition: None,
        }
    }

    pub const fn with(
        text: &'static str,
        length: isize,
        shorter: isize,
        result: isize,
        condition: Condition,
    ) -> Self {
        Self {
            text,
            length,
            shorter,
            result,
            condition: Some(condition),
        }
    }
}

/// The direction of a search.
#[derive(Clone, Copy)]
enum Way {
    Forward,
    Backward,
}

impl Machine {
    pub fn find_among(&mut self, table: &[Among]) -> Step<isize> {
        self.search(table, Way::Forward)
    }

    pub fn find_among_b(&mut self, table: &[Among]) -> Step<isize> {
        self.search(table, Way::Backward)
    }

    /// Compares an entry with the text from the cursor on, skipping the characters known to be equal.
    fn compare(&self, entry: &Among, known: isize, way: Way) -> Step<(bool, isize)> {
        let mut common = known;
        let skip = known as usize;
        let mut forward;
        let mut backward;
        let rest: &mut dyn Iterator<Item = char> = match way {
            Way::Forward => {
                forward = entry.text.chars().skip(skip);
                &mut forward
            }
            Way::Backward => {
                backward = entry.text.chars().rev().skip(skip);
                &mut backward
            }
        };
        for expected in rest {
            let found = match way {
                Way::Forward if self.cursor + common == self.limit => return Ok((true, common)),
                Way::Forward => self.char_at(self.cursor + common)?,
                Way::Backward if self.cursor - common == self.limit_backward => {
                    return Ok((true, common));
                }
                Way::Backward => self.char_at(self.cursor - 1 - common)?,
            };
            if found != expected {
                return Ok((found < expected, common));
            }
            common += 1;
        }
        Ok((false, common))
    }

    /// The last entry that is not after the text, and how much of the text it shares.
    fn closest(&self, table: &[Among], way: Way) -> Step<(usize, isize)> {
        let (mut low, mut high) = (0, table.len());
        let (mut common_low, mut common_high) = (0, 0);
        let mut is_first_inspected = false;
        loop {
            let middle = low + ((high - low) >> 1);
            let entry = table.get(middle).ok_or(Bail)?;
            let (is_before, common) = self.compare(entry, common_low.min(common_high), way)?;
            if is_before {
                high = middle;
                common_high = common;
            } else {
                low = middle;
                common_low = common;
            }
            if high - low <= 1 {
                if low > 0 || high == low || is_first_inspected {
                    return Ok((low, common_low));
                }
                is_first_inspected = true;
            }
        }
    }

    fn search(&mut self, table: &[Among], way: Way) -> Step<isize> {
        let start = self.cursor;
        let (mut index, common) = self.closest(table, way)?;
        loop {
            let entry = table.get(index).ok_or(Bail)?;
            if common >= entry.length {
                let end = match way {
                    Way::Forward => start + entry.length,
                    Way::Backward => start - entry.length,
                };
                self.cursor = end;
                let Some(condition) = entry.condition else {
                    return Ok(entry.result);
                };
                if condition(self)? {
                    self.cursor = end;
                    return Ok(entry.result);
                }
            }
            let Ok(shorter) = usize::try_from(entry.shorter) else {
                return Ok(0);
            };
            index = shorter;
        }
    }
}
