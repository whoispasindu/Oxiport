//! Small string functions that work like those of Python.

use std::borrow::Cow;
use std::ops::Range;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::chars::{is_space, is_word};
use crate::interrupt;

/// A part of a text, or nothing if the range is not valid.
pub fn part(text: &str, range: Range<usize>) -> &str {
    text.get(range).unwrap_or_default()
}

/// The text from an index on.
pub fn after(text: &str, start: usize) -> &str {
    text.get(start..).unwrap_or_default()
}

/// The text up to an index.
pub fn before(text: &str, end: usize) -> &str {
    text.get(..end).unwrap_or_default()
}

pub fn byte_at(text: &str, index: usize) -> Option<u8> {
    text.as_bytes().get(index).copied()
}

/// The character that starts at an index.
pub fn char_at(text: &str, index: usize) -> Option<char> {
    after(text, index).chars().next()
}

/// The character that ends at an index.
pub fn char_before(text: &str, index: usize) -> Option<char> {
    before(text, index).chars().next_back()
}

/// `str.find` with a start.
pub fn find(text: &str, wanted: &str, start: usize) -> Option<usize> {
    after(text, start).find(wanted).map(|found| start + found)
}

/// How many bytes from an index on fulfil a condition. The condition has to be about ASCII only.
pub fn run(text: &str, start: usize, is_wanted: impl Fn(u8) -> bool) -> usize {
    let rest = text.as_bytes().get(start..).unwrap_or_default();
    rest.iter().take_while(|&&byte| is_wanted(byte)).count()
}

/// The end of the line that an index is in, after the line break.
pub fn line_end(text: &str, index: usize) -> usize {
    find(text, "\n", index).map_or(text.len(), |found| found + 1)
}

/// `str.strip`.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `str.rstrip`.
pub fn rstrip(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

/// Whether there is something other than white space in the text.
pub fn is_filled(text: &str) -> bool {
    !text.chars().all(is_space)
}

/// `util.strip_end`.
pub fn strip_end(mut text: String) -> String {
    let end = rstrip(&text).len();
    if let Some(newline) = find(&text, "\n", end) {
        text.truncate(newline + 1);
    }
    text
}

/// `str.splitlines`.
pub fn split_lines(text: &str) -> Vec<&str> {
    let is_break = |letter: char| {
        matches!(
            letter,
            '\n'..='\r' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    };
    let mut lines = Vec::new();
    let mut rest = text;
    while let Some(end) = rest.find(is_break) {
        lines.push(before(rest, end));
        let length = match char_at(rest, end) {
            Some('\r') if byte_at(rest, end + 1) == Some(b'\n') => 2,
            letter => letter.map_or(1, char::len_utf8),
        };
        rest = after(rest, end + length);
    }
    if !rest.is_empty() {
        lines.push(rest);
    }
    lines
}

/// Replaces a tab after up to three spaces at the start of each line.
fn replace_tabs<'t>(text: &'t str, spaces: impl Fn(usize) -> usize) -> Cow<'t, str> {
    if !text.contains('\t') {
        return Cow::Borrowed(text);
    }
    let mut made = String::with_capacity(text.len() + 16);
    for line in text.split_inclusive('\n') {
        let indent = run(line, 0, |byte| byte == b' ');
        if indent <= 3 && byte_at(line, indent) == Some(b'\t') {
            made.extend(std::iter::repeat_n(' ', indent + spaces(indent)));
            made.push_str(after(line, indent + 1));
        } else {
            made.push_str(line);
        }
    }
    Cow::Owned(made)
}

/// `util.expand_leading_tab`.
pub fn expand_leading_tab(text: &str, width: usize) -> Cow<'_, str> {
    replace_tabs(text, |indent| width.saturating_sub(indent))
}

/// `util.expand_tab`.
pub fn expand_tab(text: String) -> String {
    match replace_tabs(&text, |_| 4) {
        Cow::Borrowed(_) => text,
        Cow::Owned(made) => made,
    }
}

/// Takes up to `most` spaces away from the start of each line.
pub fn trim_lines(text: &str, most: usize) -> String {
    let mut made = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let indent = run(line, 0, |byte| byte == b' ');
        made.push_str(after(line, indent.min(most)));
    }
    made
}

/// `util.escape`, added to the end of a string.
pub fn escape_into(made: &mut String, text: &str) {
    let mut start = 0;
    for (index, byte) in text.bytes().enumerate() {
        let entity = match byte {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            _ => continue,
        };
        made.push_str(part(text, start..index));
        made.push_str(entity);
        start = index + 1;
    }
    made.push_str(after(text, start));
}

/// `util.safe_entity`, added to the end of a string.
pub fn safe_into(made: &mut String, text: &str) {
    escape_into(made, &unescape(text));
}

/// The length of what may follow `&` in an entity, with the semicolon.
pub fn entity_length(text: &str) -> Option<usize> {
    if byte_at(text, 0) != Some(b'#') {
        let is_end = |letter: char| matches!(letter, '\t' | '\n' | '\x0c' | ' ' | '<' | '&' | '#');
        let mut letters = text.char_indices().take(33);
        let (end, _) = letters.find(|&(_, letter)| letter == ';' || is_end(letter))?;
        return (end > 0 && byte_at(text, end) == Some(b';')).then_some(end + 1);
    }
    let (start, count) = if matches!(byte_at(text, 1), Some(b'x' | b'X')) {
        (2, run(text, 2, |byte| byte.is_ascii_hexdigit()))
    } else {
        (1, run(text, 1, |byte| byte.is_ascii_digit()))
    };
    let is_valid = count > 0 && (start == 2 || count <= 7);
    (is_valid && byte_at(text, start + count) == Some(b';')).then_some(start + count + 1)
}

/// `util.unescape`.
pub fn unescape(text: &str) -> Cow<'_, str> {
    let Some(mut place) = text.find('&') else {
        return Cow::Borrowed(text);
    };
    let mut made = String::with_capacity(text.len());
    let mut start = 0;
    loop {
        if let Some(length) = entity_length(after(text, place + 1)) {
            made.push_str(part(text, start..place));
            start = place + 1 + length;
            if let Err(error) = push_entity(&mut made, part(text, place..start)) {
                interrupt::keep(error);
                break;
            }
        }
        match find(text, "&", start.max(place + 1)) {
            Some(next) => place = next,
            None => break,
        }
    }
    made.push_str(after(text, start));
    Cow::Owned(made)
}

/// Adds what an entity stands for. Python knows all their names.
fn push_entity(made: &mut String, entity: &str) -> PyResult<()> {
    match entity {
        "&amp;" => made.push('&'),
        "&lt;" => made.push('<'),
        "&gt;" => made.push('>'),
        "&quot;" | "&#34;" => made.push('"'),
        "&#39;" => made.push('\''),
        "&nbsp;" => made.push('\u{a0}'),
        _ => {
            let found: String = Python::attach(|py| {
                let unescape = py.import("html")?.getattr("unescape")?;
                unescape.call1((entity,))?.extract()
            })?;
            made.push_str(&found);
        }
    }
    Ok(())
}

/// Whether there is a backslash and a punctuation mark at an index.
pub fn is_escape(text: &str, index: usize) -> bool {
    byte_at(text, index) == Some(b'\\')
        && byte_at(text, index + 1).is_some_and(|byte| byte.is_ascii_punctuation())
}

/// `helpers.unescape_char`.
pub fn unescape_char(text: &str) -> String {
    let mut made = String::with_capacity(text.len());
    let mut start = 0;
    let mut from = 0;
    while let Some(place) = find(text, "\\", from) {
        if is_escape(text, place) {
            made.push_str(part(text, start..place));
            start = place + 1;
            from = place + 2;
        } else {
            from = place + 1;
        }
    }
    made.push_str(after(text, start));
    made
}

/// `str.lower`, and `str.upper` after it if wanted.
pub fn change_case(text: String, is_upper: bool) -> String {
    if text.is_ascii() {
        return if is_upper {
            text.to_ascii_uppercase()
        } else {
            text.to_ascii_lowercase()
        };
    }
    let found = Python::attach(|py| -> PyResult<String> {
        let mut changed = PyString::new(py, &text).call_method0("lower")?;
        if is_upper {
            changed = changed.call_method0("upper")?;
        }
        changed.extract()
    });
    found.unwrap_or_else(|error| {
        interrupt::keep(error);
        text
    })
}

/// `util.unikey`.
pub fn unikey(text: &str) -> String {
    let words = text.split(is_space).filter(|word| !word.is_empty());
    let mut key = String::with_capacity(text.len());
    for word in words {
        if !key.is_empty() {
            key.push(' ');
        }
        key.push_str(word);
    }
    change_case(key, true)
}

/// `util.striptags`.
pub fn strip_tags(text: &str) -> String {
    if !text.contains('<') {
        return text.to_owned();
    }
    let text = strip_images(text);
    let mut made = String::with_capacity(text.len());
    let (mut start, mut from) = (0, 0);
    let mut has_comments = true;
    while let Some(place) = find(&text, "<", from) {
        let comment = (has_comments && after(&text, place).starts_with("<!--"))
            .then(|| find(&text, "-->", place + 4));
        has_comments &= comment != Some(None);
        let comment = comment
            .flatten()
            .filter(|&end| !part(&text, place..end).contains('\n'))
            .map(|end| end + 3);
        let Some(end) = comment.or_else(|| find(&text, ">", place).map(|end| end + 1)) else {
            break;
        };
        made.push_str(part(&text, start..place));
        (start, from) = (end, end);
    }
    made.push_str(after(&text, start));
    made
}

/// Puts the text of images in their place.
fn strip_images(text: &str) -> Cow<'_, str> {
    let mut made = String::new();
    let (mut start, mut from) = (0, 0);
    while let Some(place) = find(text, "<img", from) {
        from = place + 4;
        if let Some((name, end)) = image_text(text, from) {
            made.push_str(part(text, start..place));
            made.push_str(name);
            (start, from) = (end, end);
        }
    }
    if start == 0 {
        return Cow::Borrowed(text);
    }
    made.push_str(after(text, start));
    Cow::Owned(made)
}

/// The last `alt` of an image and the end of its tag.
fn image_text(text: &str, start: usize) -> Option<(&str, usize)> {
    if char_at(text, start).is_some_and(is_word) {
        return None;
    }
    let mut end = find(text, ">", start).unwrap_or(text.len());
    while let Some(found) = part(text, start..end).rfind("alt=") {
        let place = start + found;
        end = place;
        if char_before(text, place).is_some_and(is_word) {
            continue;
        }
        let quote = match byte_at(text, place + 4) {
            Some(b'"') => "\"",
            Some(b'\'') => "'",
            _ => continue,
        };
        if let Some(close) = find(text, quote, place + 5)
            && let Some(close_tag) = find(text, ">", close + 1)
        {
            return Some((part(text, place + 5..close), close_tag + 1));
        }
    }
    None
}
