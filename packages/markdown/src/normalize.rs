//! `NormalizeWhitespace`, the first step.

use std::borrow::Cow;

use crate::text::{ETX, STX};

/// Removes placeholders, unifies the ends of lines, replaces tabs and empties lines of spaces.
pub fn normalize(source: &str, tab: usize) -> String {
    let source = clean(source);
    let mut text = String::with_capacity(source.len() + 16);
    for (index, line) in source.split('\n').enumerate() {
        if index > 0 {
            text.push('\n');
        }
        let start = text.len();
        expand(line, tab, &mut text);
        if index > 0 && text.as_bytes()[start..].iter().all(|&byte| byte == b' ') {
            text.truncate(start);
        }
    }
    text.push_str("\n\n");
    text
}

fn clean(source: &str) -> Cow<'_, str> {
    if !source.contains([STX, ETX, '\r']) {
        return Cow::Borrowed(source);
    }
    let source = source.replace([STX, ETX], "");
    Cow::Owned(source.replace("\r\n", "\n").replace('\r', "\n"))
}

fn expand(line: &str, tab: usize, text: &mut String) {
    let mut column = 0;
    for (index, piece) in line.split('\t').enumerate() {
        if index > 0 {
            let width = tab - column % tab;
            text.extend(std::iter::repeat_n(' ', width));
            column += width;
        }
        text.push_str(piece);
        column += piece.chars().count();
    }
}
