//! Reads Python texts and performs character-indexed string operations.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::stop::{Found, Stop};
use crate::types::HeaderStyle;

/// From how many characters on Python must not keep the text a second time, as UTF-8.
const BIG: usize = 1000;
/// Inputs past this size stay with Python to avoid duplicate large text buffers.
const MAX_CHARS: usize = 1 << 20;

/// The text of a `str`. One with half of a surrogate pair is not for Rust.
pub fn read<'a>(string: &'a Bound<'_, PyString>) -> Found<Cow<'a, str>> {
    let len = string.len()?;
    if len > MAX_CHARS {
        return Err(Stop::NotMine);
    }
    if len < BIG {
        return string.to_cow().map_err(|_| Stop::NotMine);
    }
    let bytes = string.encode_utf8().map_err(|_| Stop::NotMine)?;
    let text = std::str::from_utf8(bytes.as_bytes()).map_err(|_| Stop::NotMine)?;
    Ok(Cow::Owned(text.to_owned()))
}

/// Reads an exact `str` object into an owned `String`.
pub fn read_owned(value: &Bound<'_, PyAny>) -> Found<String> {
    let string = value.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    Ok(read(string)?.into_owned())
}

/// Whether every byte is printable ASCII (`0x20..=0x7e`), with no control or escape characters.
pub fn is_plain_ascii(text: &str) -> bool {
    text.bytes().all(|byte| matches!(byte, b' '..=b'~'))
}

/// Replaces `"None"` with the column's configured `none_format` string, if any.
pub fn replace_none<'a>(raw: &'a str, none_fmt: Option<&'a Option<String>>) -> &'a str {
    if raw == "None"
        && let Some(Some(replacement)) = none_fmt
    {
        return replacement;
    }
    raw
}

/// Expands tab characters with tab size 8, matching Python's `str.expandtabs()`.
pub fn expand_tabs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut column: usize = 0;
    for ch in text.chars() {
        match ch {
            '\t' => {
                let spaces = 8 - (column % 8);
                push_spaces(&mut out, spaces);
                column += spaces;
            }
            '\n' | '\r' => {
                out.push(ch);
                column = 0;
            }
            _ => {
                out.push(ch);
                column += 1;
            }
        }
    }
    out
}

/// Appends `count` ASCII space characters to `out`.
pub fn push_spaces(out: &mut String, count: usize) {
    out.extend(std::iter::repeat_n(' ', count));
}

/// Returns the prefix of at most `max_chars` Unicode scalar values.
pub fn slice_prefix(text: &str, max_chars: usize) -> &str {
    match text.char_indices().nth(max_chars) {
        Some((byte_idx, _)) => text.get(..byte_idx).unwrap_or(text),
        None => text,
    }
}

/// Returns the substring starting at character index `start`.
pub fn slice_from(text: &str, start: usize) -> &str {
    match text.char_indices().nth(start) {
        Some((byte_idx, _)) => text.get(byte_idx..).unwrap_or_default(),
        None => "",
    }
}

/// Returns the substring with the last `drop` Unicode scalar values removed.
pub fn slice_drop_last(text: &str, drop: usize) -> &str {
    if drop == 0 {
        return text;
    }
    let total = text.chars().count();
    let keep = total.saturating_sub(drop);
    slice_prefix(text, keep)
}

/// Returns the substring matching Python's `text[left:-right]` when `right > 0`.
pub fn slice_trim(text: &str, left: usize, right: usize) -> Option<&str> {
    if right == 0 {
        return None;
    }
    let total = text.chars().count();
    let end = total.saturating_sub(right);
    if left >= end {
        return Some("");
    }
    let start_byte = text.char_indices().nth(left).map_or(text.len(), |(i, _)| i);
    let end_byte = text.char_indices().nth(end).map_or(text.len(), |(i, _)| i);
    text.get(start_byte..end_byte)
}

/// Applies `header_style` to a field name, delegating non-ASCII case rules to Python.
pub fn apply_header_style(py: Python<'_>, field: &str, style: HeaderStyle) -> Found<String> {
    if style == HeaderStyle::None {
        return Ok(field.to_owned());
    }
    if field.is_ascii() {
        return Ok(ascii_header_style(field, style));
    }
    let method = match style {
        HeaderStyle::Cap => pyo3::intern!(py, "capitalize"),
        HeaderStyle::Title => pyo3::intern!(py, "title"),
        HeaderStyle::Upper => pyo3::intern!(py, "upper"),
        HeaderStyle::Lower => pyo3::intern!(py, "lower"),
        HeaderStyle::None => return Ok(field.to_owned()),
    };
    let styled = PyString::new(py, field).call_method0(method)?;
    read_owned(&styled)
}

fn ascii_header_style(field: &str, style: HeaderStyle) -> String {
    match style {
        HeaderStyle::None => field.to_owned(),
        HeaderStyle::Upper => field.to_ascii_uppercase(),
        HeaderStyle::Lower => field.to_ascii_lowercase(),
        HeaderStyle::Cap => {
            let mut out = String::with_capacity(field.len());
            let mut chars = field.chars();
            if let Some(first) = chars.next() {
                out.push(first.to_ascii_uppercase());
                for ch in chars {
                    out.push(ch.to_ascii_lowercase());
                }
            }
            out
        }
        HeaderStyle::Title => {
            let mut out = String::with_capacity(field.len());
            let mut prev_cased = false;
            for ch in field.chars() {
                let is_cased = ch.is_ascii_alphabetic();
                if is_cased {
                    out.push(if prev_cased {
                        ch.to_ascii_lowercase()
                    } else {
                        ch.to_ascii_uppercase()
                    });
                } else {
                    out.push(ch);
                }
                prev_cased = is_cased;
            }
            out
        }
    }
}
