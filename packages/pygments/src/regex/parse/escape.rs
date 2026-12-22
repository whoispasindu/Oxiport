//! Escapes such as `\d` and `\x41`.

use super::super::node::{At, Node};
use super::super::set::{Oracle, Set, Wide, ascii_where};
use super::{IGNORE_CASE, Parser};

/// What an escape means.
pub enum Escape {
    Char(char),
    Class(Set),
}

impl Parser<'_> {
    /// An escape outside a set. The backslash has been read.
    pub fn escape(&mut self) -> Option<Node> {
        let ch = self.peek()?;
        let at = match ch {
            'A' => At::Start,
            'Z' => At::End,
            'b' => At::WordEdge,
            'B' => At::WordInside,
            '0' => {
                self.next();
                return self.octal(2).map(|ch| self.literal(ch));
            }
            '1'..='9' => return self.same(),
            _ => {
                return Some(match self.shared_escape()? {
                    Escape::Char(ch) => self.literal(ch),
                    Escape::Class(set) => Node::Set(set),
                });
            }
        };
        self.next();
        Some(Node::At(at))
    }

    /// An escape inside a set. The backslash has been read.
    pub fn set_escape(&mut self) -> Option<Escape> {
        match self.peek()? {
            'b' => {
                self.next();
                Some(Escape::Char('\x08'))
            }
            '0'..='7' => self.octal(3).map(Escape::Char),
            '8' | '9' => None,
            _ => self.shared_escape(),
        }
    }

    fn shared_escape(&mut self) -> Option<Escape> {
        Some(Escape::Char(match self.next()? {
            'a' => '\x07',
            'f' => '\x0c',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\x0b',
            'x' => self.hex(2)?,
            'u' => self.hex(4)?,
            'U' => self.hex(8)?,
            ch if ch.is_ascii_alphabetic() => return class(ch).map(Escape::Class),
            ch => ch,
        }))
    }

    fn hex(&mut self, length: usize) -> Option<char> {
        let digits = self.take_while(length, |ch| ch.is_ascii_hexdigit());
        let code = u32::from_str_radix(digits, 16).ok()?;
        (digits.len() == length).then(|| char::from_u32(code))?
    }

    fn octal(&mut self, longest: usize) -> Option<char> {
        let digits = self.take_while(longest, |ch| matches!(ch, '0'..='7'));
        let code = if digits.is_empty() {
            0
        } else {
            u8::from_str_radix(digits, 8).ok()?
        };
        Some(char::from(code))
    }

    /// The text of an earlier group, such as `\1`.
    fn same(&mut self) -> Option<Node> {
        let digits = self.take_while(2, |ch| ch.is_ascii_digit());
        let is_octal = digits.len() == 2 && digits.bytes().all(|digit| digit < b'8');
        if is_octal && self.peek().is_some_and(|ch| matches!(ch, '0'..='7')) {
            return None;
        }
        self.same_as(digits.parse().ok()?)
    }

    /// The text of an earlier group with this number.
    pub fn same_as(&self, group: usize) -> Option<Node> {
        let last = self.groups_before_look.unwrap_or(self.groups);
        let is_known = group <= last && !self.open.contains(&group);
        let any_case = self.has(IGNORE_CASE);
        is_known.then_some(Node::Same { group, any_case })
    }
}

/// The characters of `\d` and the like.
pub fn class(letter: char) -> Option<Set> {
    let lower = match letter.to_ascii_lowercase() {
        'd' => ascii_where(|byte| byte.is_ascii_digit()),
        's' => ascii_where(|byte| matches!(byte, b'\t'..=b'\r' | 0x1c..=0x1f | b' ')),
        'w' => Set::word().ascii,
        _ => return None,
    };
    Some(Set {
        ascii: if letter.is_ascii_uppercase() {
            !lower
        } else {
            lower
        },
        wide: Wide::Ask(Oracle::new(&format!("\\{letter}"), 0)),
    })
}
