//! A position in the text being read, and the farthest place where something did not fit.

use pyo3::PyErr;

/// Why reading stopped.
#[derive(Debug)]
pub enum Stop {
    /// The text is not JSON5. The error is at [`Cursor::farthest`].
    Syntax,
    /// The text is nested deeper than [`crate::depth::LIMIT`] allows.
    TooDeep,
    /// Python raised an exception.
    Python(PyErr),
}

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Python(error)
    }
}

/// Walks over the text one character at a time.
#[derive(Debug)]
pub struct Cursor<'a> {
    text: &'a str,
    pos: usize,
    farthest: usize,
    reached_end: bool,
}

impl<'a> Cursor<'a> {
    /// Start at the beginning of `text`.
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            pos: 0,
            farthest: 0,
            reached_end: false,
        }
    }

    /// The current byte offset.
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// The farthest byte offset where the text did not fit, which is where errors are reported.
    pub fn farthest(&self) -> usize {
        self.farthest
    }

    /// Whether the end of the text was looked at, so more text could change the result.
    pub fn reached_end(&self) -> bool {
        self.reached_end
    }

    /// Go to a byte offset returned by [`Cursor::pos`].
    pub fn go_to(&mut self, pos: usize) {
        self.pos = pos;
    }

    /// The text from `start` to the current offset.
    pub fn since(&self, start: usize) -> &'a str {
        self.text.get(start..self.pos).unwrap_or_default()
    }

    /// The character here.
    pub fn peek(&mut self) -> Option<char> {
        let ch = self
            .text
            .get(self.pos..)
            .and_then(|rest| rest.chars().next());
        self.reached_end |= ch.is_none();
        ch
    }

    /// Take the character here.
    pub fn next(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    /// Move on while `keep` accepts the bytes. `keep` must accept every byte of a character or none.
    pub fn skip_bytes(&mut self, keep: impl Fn(u8) -> bool) {
        let rest = self.text.as_bytes().get(self.pos..).unwrap_or_default();
        let length = rest.iter().position(|&byte| !keep(byte));
        self.reached_end |= length.is_none();
        self.pos += length.unwrap_or(rest.len());
    }

    /// Note that something did not fit here.
    pub fn mark(&mut self) {
        self.farthest = self.farthest.max(self.pos);
    }

    /// Note that something did not fit after the character here, or here at the end of the text.
    pub fn mark_next(&mut self) {
        let width = self.peek().map_or(0, char::len_utf8);
        self.farthest = self.farthest.max(self.pos + width);
    }

    /// Set [`Cursor::farthest`] back to an earlier value.
    pub fn forget_marks(&mut self, farthest: usize) {
        self.farthest = farthest;
    }

    /// Mark this place and stop.
    pub fn fail<T>(&mut self) -> Result<T, Stop> {
        self.mark();
        Err(Stop::Syntax)
    }

    /// Take `wanted` if it is here, or mark this place.
    pub fn eat(&mut self, wanted: char) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.pos += wanted.len_utf8();
        } else {
            self.mark();
        }
        found
    }

    /// Take a whole word, or mark the first character that differs and stay here.
    pub fn eat_word(&mut self, word: &str) -> bool {
        let start = self.pos;
        let found = word.chars().all(|ch| self.eat(ch));
        if !found {
            self.pos = start;
        }
        found
    }
}
