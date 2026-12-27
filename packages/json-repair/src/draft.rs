//! A string while it is being read.

use crate::chars::is_space;
use crate::cursor::Parser;

/// The result of an earlier look for a character: where it started and what it found.
#[derive(Debug)]
struct Look {
    targets: Vec<char>,
    start: isize,
    found: Option<isize>,
}

/// The part of a string that was read, and what is known about the rest.
#[derive(Debug)]
pub struct Draft {
    /// The string has no quote at the start.
    pub is_bare: bool,
    /// The string starts with two quotes.
    pub is_doubled: bool,
    /// The quote at the start.
    pub opening: char,
    /// The quote that ends the string.
    pub closing: char,
    /// How many low quotes are open.
    pub spans: usize,
    /// A quote inside the string waits for its partner.
    pub has_open_quote: bool,
    /// A quote inside the string found its partner.
    pub has_closed_quote: bool,
    /// The next bracket belongs to the string.
    pub expects_container: bool,
    /// The open brackets that belong to the string.
    pub containers: Vec<char>,
    /// There is no quote or bracket in the rest of the text.
    pub is_endless: bool,
    /// How many braces in the string are open.
    pub braces: usize,
    codes: Vec<u32>,
    class_unchecked: Option<usize>,
    class_has_space: bool,
    looks: Vec<Look>,
}

impl Draft {
    /// An empty string between these quotes.
    pub fn new(opening: char, closing: char) -> Self {
        Self {
            is_bare: false,
            is_doubled: false,
            opening,
            closing,
            spans: 0,
            has_open_quote: false,
            has_closed_quote: false,
            expects_container: false,
            containers: Vec::new(),
            is_endless: false,
            braces: 0,
            codes: Vec::new(),
            class_unchecked: None,
            class_has_space: false,
            looks: Vec::new(),
        }
    }

    /// The quote that is looked for right now.
    pub fn active(&self) -> char {
        if self.spans > 0 { '\0' } else { self.closing }
    }

    /// Whether the last character is this one.
    pub fn ends_with(&self, letter: char) -> bool {
        self.codes.last() == Some(&u32::from(letter))
    }

    /// Whether nothing was read yet.
    pub fn is_empty(&self) -> bool {
        self.codes.is_empty()
    }

    /// Adds a code point.
    pub fn push(&mut self, code: u32) {
        self.codes.push(code);
        match char::from_u32(code) {
            Some('{') => self.braces += 1,
            Some('}') => self.braces = self.braces.saturating_sub(1),
            Some('[') => {
                self.class_unchecked = Some(self.codes.len());
                self.class_has_space = false;
            }
            Some(']') => self.class_unchecked = None,
            _ => {}
        }
    }

    /// Adds characters that are no brackets.
    pub fn extend_plain(&mut self, letters: &[char]) {
        self.codes
            .extend(letters.iter().map(|letter| u32::from(*letter)));
    }

    /// Takes the last character away.
    pub fn pop(&mut self) {
        self.codes.pop();
    }

    /// Whether the text since the last `[` has no spaces.
    pub fn is_in_class(&mut self) -> bool {
        let Some(start) = self.class_unchecked else {
            return false;
        };
        if !self.class_has_space {
            let inside = self.codes.get(start..).unwrap_or_default();
            self.class_has_space = inside
                .iter()
                .any(|code| char::from_u32(*code).is_some_and(is_space));
            self.class_unchecked = Some(self.codes.len());
        }
        !self.class_has_space
    }

    /// The finished string.
    pub fn finish(self) -> Vec<u32> {
        self.codes
    }

    /// `Parser::find` that remembers earlier results.
    pub fn look(&mut self, parser: &Parser, targets: &[char], offset: isize) -> isize {
        let start = parser.index + offset;
        let known = self.looks.iter().position(|look| look.targets == targets);
        if let Some(look) = known.and_then(|place| self.looks.get(place)) {
            match look.found {
                None if start >= look.start => return parser.end() - parser.index,
                Some(found) if (look.start..=found).contains(&start) => {
                    return found - parser.index;
                }
                _ => {}
            }
        }
        let result = parser.find(targets, offset);
        let found = parser.index + result;
        let look = Look {
            targets: targets.to_vec(),
            start,
            found: parser.at(result).is_some().then_some(found),
        };
        let is_escaped = found != 0 && parser.get(found - 1) == Some('\\');
        if look.found.is_none() || !is_escaped {
            match known.and_then(|place| self.looks.get_mut(place)) {
                Some(old) => *old = look,
                None => self.looks.push(look),
            }
        }
        result
    }
}
