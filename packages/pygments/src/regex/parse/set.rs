//! Sets such as `[^a-z_]`.

use super::super::node::Node;
use super::super::set::{Oracle, Set, Wide, ascii_range};
use super::escape::Escape;
use super::{IGNORE_CASE, Parser};

/// The parts of a set that have been read so far.
#[derive(Default)]
struct Parts {
    ascii: u128,
    is_empty: bool,
    has_letters: bool,
    has_wide: bool,
    has_class: bool,
}

impl Parts {
    fn add(&mut self, low: char, high: char) {
        self.is_empty = false;
        self.has_wide |= !high.is_ascii();
        let added = ascii_range(low, high);
        self.has_letters |= added & (ascii_range('a', 'z') | ascii_range('A', 'Z')) != 0;
        self.ascii |= added;
    }
}

impl Parser<'_> {
    /// A set. The opening bracket has been read.
    pub fn set(&mut self) -> Option<Node> {
        let start = self.at - 1;
        if self.peek() == Some('[') {
            return None;
        }
        let negate = self.take("^");
        let mut parts = Parts {
            is_empty: true,
            ..Parts::default()
        };
        while parts.is_empty || !self.take("]") {
            self.set_part(&mut parts)?;
        }
        let source = self.source.get(start..self.at)?;
        Some(Node::Set(self.finish(&parts, negate, source)))
    }

    fn set_part(&mut self, parts: &mut Parts) -> Option<()> {
        let ch = self.next()?;
        if matches!(ch, '-' | '&' | '~' | '|') && self.peek() == Some(ch) {
            return None;
        }
        let low = match ch {
            '\\' => self.set_escape()?,
            _ => Escape::Char(ch),
        };
        let is_range = self.peek() == Some('-') && !self.rest().starts_with("-]");
        match low {
            Escape::Class(_) if is_range => return None,
            Escape::Class(set) => {
                parts.is_empty = false;
                parts.has_class = true;
                parts.ascii |= set.ascii;
            }
            Escape::Char(low) if is_range => {
                self.next();
                let high = match self.next()? {
                    '-' => return None,
                    '\\' => match self.set_escape()? {
                        Escape::Char(high) => high,
                        Escape::Class(_) => return None,
                    },
                    high => high,
                };
                if low > high {
                    return None;
                }
                parts.add(low, high);
            }
            Escape::Char(ch) => parts.add(ch, ch),
        }
        Some(())
    }

    fn finish(&self, parts: &Parts, negate: bool, source: &str) -> Set {
        let ignore_case = self.has(IGNORE_CASE);
        let needs_python = parts.has_class || parts.has_wide || ignore_case && parts.has_letters;
        let oracle = || Oracle::new(source, self.flags & IGNORE_CASE);
        let ascii = if ignore_case && parts.has_wide {
            self.ascii_of(&oracle())
        } else {
            let ascii = if ignore_case {
                with_both_cases(parts.ascii)
            } else {
                parts.ascii
            };
            if negate { !ascii } else { ascii }
        };
        let wide = match needs_python {
            true => Wide::Ask(oracle()),
            false if negate => Wide::All,
            false => Wide::None,
        };
        Set { ascii, wide }
    }
}

fn with_both_cases(ascii: u128) -> u128 {
    let upper = ascii & ascii_range('A', 'Z');
    let lower = ascii & ascii_range('a', 'z');
    ascii | upper << 32 | lower >> 32
}
