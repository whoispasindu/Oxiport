//! Text for Python, which can hold half of a surrogate pair.

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyString};

/// Text as UTF-8, where surrogates take three bytes like Python's `surrogatepass`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Text(Vec<u8>);

impl Text {
    /// Whether there is nothing in the text.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the text is this one.
    pub fn is(&self, other: &str) -> bool {
        self.0 == other.as_bytes()
    }

    /// The characters of the text, or half of a surrogate pair where it has one.
    pub fn parts(&self) -> impl Iterator<Item = Result<char, u32>> {
        let mut rest = self.0.as_slice();
        std::iter::from_fn(move || {
            let first = *rest.first()?;
            let length = match first {
                0..0x80 => 1,
                0x80..0xe0 => 2,
                0xe0..0xf0 => 3,
                _ => 4,
            };
            let (bytes, after) = rest.split_at_checked(length)?;
            rest = after;
            let start = u32::from(first) & (0xff >> (length + 1));
            let start = if length == 1 { u32::from(first) } else { start };
            let code = bytes
                .iter()
                .skip(1)
                .fold(start, |code, byte| code << 6 | u32::from(byte & 0x3f));
            Some(char::from_u32(code).ok_or(code))
        })
    }

    /// Adds a character or a surrogate.
    pub fn push(&mut self, code: u32) {
        match char::from_u32(code) {
            Some(letter) if letter.is_ascii() => self.0.extend(u8::try_from(code)),
            Some(letter) => self
                .0
                .extend_from_slice(letter.encode_utf8(&mut [0; 4]).as_bytes()),
            None => self.0.extend(
                [
                    0xe0 | code >> 12,
                    0x80 | code >> 6 & 0x3f,
                    0x80 | code & 0x3f,
                ]
                .map(low),
            ),
        }
    }

    /// Adds characters.
    pub fn push_all(&mut self, letters: &[char]) {
        self.0.reserve(letters.len());
        if letters.iter().all(char::is_ascii) {
            let codes = letters.iter().map(|letter| low(u32::from(*letter)));
            self.0.extend(codes);
        } else {
            letters
                .iter()
                .for_each(|letter| self.push(u32::from(*letter)));
        }
    }

    /// Adds the other text and is true, if JSON can hold that text as it is.
    pub fn push_plain(&mut self, other: &Self) -> bool {
        let is_plain = |byte: &u8| matches!(byte, b' '..=b'~') && !matches!(byte, b'"' | b'\\');
        let is_plain = other.0.iter().all(is_plain);
        if is_plain {
            self.0.extend_from_slice(&other.0);
        }
        is_plain
    }

    /// Adds text that has no surrogates.
    pub fn push_str(&mut self, text: &str) {
        self.0.extend_from_slice(text.as_bytes());
    }

    /// The text as a Python string.
    pub fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyString>> {
        match std::str::from_utf8(&self.0) {
            Ok(text) => Ok(PyString::new(py, text)),
            Err(_) => Ok(PyBytes::new(py, &self.0)
                .call_method1("decode", ("utf-8", "surrogatepass"))?
                .cast_into()?),
        }
    }
}

fn low(value: u32) -> u8 {
    value.to_le_bytes()[0]
}

impl FromIterator<u32> for Text {
    fn from_iter<I: IntoIterator<Item = u32>>(codes: I) -> Self {
        let codes = codes.into_iter();
        let mut text = Self(Vec::with_capacity(codes.size_hint().0));
        codes.for_each(|code| text.push(code));
        text
    }
}

impl FromIterator<char> for Text {
    fn from_iter<I: IntoIterator<Item = char>>(letters: I) -> Self {
        letters.into_iter().map(u32::from).collect()
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Self(text.as_bytes().to_vec())
    }
}
