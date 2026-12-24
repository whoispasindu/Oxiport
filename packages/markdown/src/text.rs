//! Small string functions that work like those of Python.

use std::borrow::Cow;
use std::ops::Range;

use crate::chars::is_space;

/// The original Python code has to do this step.
#[derive(Debug)]
pub struct Decline;

/// Comes before every placeholder.
pub const STX: char = '\u{2}';
/// Comes after every placeholder.
pub const ETX: char = '\u{3}';
/// Stands for `&` in links to mail addresses.
pub const AMP: &str = "\u{2}amp\u{3}";

/// A part of a text, or nothing if the range is not valid.
pub fn part(text: &str, range: Range<usize>) -> &str {
    text.get(range).unwrap_or_default()
}

/// The text from an index on.
pub fn after(text: &str, start: usize) -> &str {
    text.get(start..).unwrap_or_default()
}

/// A part of a block, without copying where the block itself is no copy.
pub fn cut<'t>(text: &Cow<'t, str>, range: Range<usize>) -> Cow<'t, str> {
    match text {
        Cow::Borrowed(text) => Cow::Borrowed(part(text, range)),
        Cow::Owned(text) => Cow::Owned(part(text, range).to_owned()),
    }
}

/// `str.strip`.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `str.lstrip`.
pub fn lstrip(text: &str) -> &str {
    text.trim_start_matches(is_space)
}

/// `str.rstrip`.
pub fn rstrip(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

/// Whether there is something other than white space in the text.
pub fn is_filled(text: &str) -> bool {
    !strip(text).is_empty()
}

/// How many of the byte `letter` follow each other from `start` on.
pub fn run_of(text: &str, start: usize, letter: u8) -> usize {
    let rest = text.as_bytes().get(start..).unwrap_or_default();
    rest.iter().take_while(|&&each| each == letter).count()
}

/// The character that starts at an index.
pub fn char_at(text: &str, index: usize) -> Option<char> {
    text.get(index..)?.chars().next()
}

/// The character that ends at an index.
pub fn char_before(text: &str, index: usize) -> Option<char> {
    text.get(..index)?.chars().next_back()
}

/// The end of the line that an index is in.
pub fn line_end(text: &str, index: usize) -> usize {
    after(text, index)
        .find('\n')
        .map_or(text.len(), |found| index + found)
}

/// `util.code_escape`.
pub fn escape_code(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + 16);
    for piece in text.split_inclusive(['&', '<', '>']) {
        let (kept, entity) = match piece.as_bytes().last() {
            Some(b'&') => (1, "&amp;"),
            Some(b'<') => (1, "&lt;"),
            Some(b'>') => (1, "&gt;"),
            _ => (0, ""),
        };
        escaped.push_str(part(piece, 0..piece.len() - kept));
        escaped.push_str(entity);
    }
    escaped
}
