//! The text being read. Positions are byte offsets.

/// Text with lookups that never go out of bounds.
#[derive(Clone, Copy)]
pub struct Source<'a>(pub &'a str);

impl<'a> Source<'a> {
    /// The text between two positions.
    pub fn slice(self, start: usize, end: usize) -> &'a str {
        self.0.get(start..end).unwrap_or_default()
    }

    /// The text from a position on.
    pub fn rest(self, pos: usize) -> &'a str {
        self.0.get(pos..).unwrap_or_default()
    }

    /// The byte at a position.
    pub fn byte(self, pos: usize) -> Option<u8> {
        self.0.as_bytes().get(pos).copied()
    }

    /// The character at a position.
    pub fn at(self, pos: usize) -> Option<char> {
        match self.byte(pos)? {
            byte if byte.is_ascii() => Some(char::from(byte)),
            _ => self.rest(pos).chars().next(),
        }
    }

    /// The character before a position.
    pub fn before(self, pos: usize) -> Option<char> {
        self.0.get(..pos)?.chars().next_back()
    }

    /// Whether `wanted` is at a position.
    pub fn starts(self, pos: usize, wanted: &str) -> bool {
        self.rest(pos).starts_with(wanted)
    }

    /// The end of the characters that `keep` accepts.
    pub fn run(self, start: usize, keep: impl Fn(char) -> bool) -> usize {
        let rest = self.rest(start);
        rest.find(|ch| !keep(ch))
            .map_or(self.0.len(), |length| start + length)
    }

    /// The position after the character here.
    pub fn after(self, pos: usize) -> usize {
        pos + self.at(pos).map_or(1, char::len_utf8)
    }
}
