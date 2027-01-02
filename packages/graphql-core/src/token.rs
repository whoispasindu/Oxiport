//! Source offsets are in characters. The byte range is for copying the spelling.

use std::ops::Range;

#[derive(Debug, Default)]
pub struct Token {
    pub kind: &'static str,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
    pub bytes: Range<usize>,
    pub value: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub total: usize,
    pub lexical: usize,
    pub comments: usize,
    pub length: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            total: usize::MAX,
            lexical: usize::MAX,
            comments: usize::MAX,
            length: usize::MAX,
        }
    }
}
