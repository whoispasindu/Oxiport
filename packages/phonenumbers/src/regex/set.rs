//! Sets of characters.

use crate::chars;

/// A set of characters: a mask for ASCII, and ranges and classes for the rest.
#[derive(Clone, Debug, Default)]
pub struct Set {
    pub ascii: u128,
    ranges: Vec<(u32, u32)>,
    decimal: bool,
    space: bool,
    negated: bool,
}

const DIGITS: u128 = 0x3ff << 48;
const SPACES: u128 = 0b1_1111 << 9 | 0b1_1111 << 28;

/// Characters outside ASCII that Python treats as equal to a letter when it ignores case.
const ODD_CASES: [(char, char); 6] = [
    ('i', '\u{130}'),
    ('i', '\u{131}'),
    ('k', '\u{212a}'),
    ('s', '\u{17f}'),
    ('\u{434}', '\u{1c81}'),
    ('\u{43e}', '\u{1c82}'),
];

impl Set {
    /// Add every character from `low` to `high`.
    pub fn add_range(&mut self, low: char, high: char) {
        for code in low as u32..=(high as u32).min(127) {
            self.ascii |= 1 << code;
        }
        if high as u32 > 127 {
            self.ranges.push((low as u32, high as u32));
        }
    }

    /// Add a character.
    pub fn add(&mut self, c: char) {
        self.add_range(c, c);
    }

    /// Add `\d` or `\s`; other letters return false.
    pub fn add_class(&mut self, letter: char) -> bool {
        match letter {
            'd' => {
                self.decimal = true;
                self.ascii |= DIGITS;
            }
            's' => {
                self.space = true;
                self.ascii |= SPACES;
            }
            _ => return false,
        }
        true
    }

    /// Add the other case of every letter in a range.
    pub fn add_cases(&mut self, low: char, high: char) {
        for c in low..=high {
            for other in c.to_lowercase().chain(c.to_uppercase()) {
                self.add(other);
            }
            for (letter, odd) in ODD_CASES {
                if c.to_lowercase().eq([letter]) {
                    self.add(odd);
                }
            }
        }
    }

    /// Turn it into the set of all other characters.
    pub fn negate(&mut self) {
        self.negated = !self.negated;
        self.ascii = !self.ascii;
    }

    /// Whether it holds the character with this code.
    pub fn contains(&self, code: u32) -> bool {
        if code < 128 {
            return self.ascii >> code & 1 == 1;
        }
        let listed = self
            .ranges
            .iter()
            .any(|&(low, high)| low <= code && code <= high);
        (listed || self.in_class(code)) != self.negated
    }

    fn in_class(&self, code: u32) -> bool {
        if !self.decimal && !self.space {
            return false;
        }
        let Some(info) = char::from_u32(code).map(chars::info) else {
            return false;
        };
        self.decimal && info.is_decimal() || self.space && info.is_space()
    }

    /// Whether it can hold characters outside ASCII.
    pub fn beyond_ascii(&self) -> bool {
        self.negated || self.decimal || self.space || !self.ranges.is_empty()
    }
}
