//! XML text escaping, whitespace checks, and attribute validation.

use pyo3::exceptions::PyUnicodeEncodeError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyString};

use crate::stop::{Found, Stop};
use crate::write::number::write_decimal_u64;

/// Maximum number of Unicode code points Excel permits in a cell string.
pub const MAX_TEXT_CHARS: usize = 32_767;

/// The text of a Python string in UTF-8, declining lone surrogates.
pub struct Utf8<'py>(Bound<'py, PyBytes>);

impl Utf8<'_> {
    /// Borrows the text.
    pub fn as_str(&self) -> Found<&str> {
        std::str::from_utf8(self.0.as_bytes()).map_err(|_| Stop::NotMine)
    }
}

/// Encodes a Python string.
pub fn utf8<'py>(py: Python<'py>, value: &Bound<'py, PyString>) -> Found<Utf8<'py>> {
    match value.encode_utf8() {
        Ok(bytes) => Ok(Utf8(bytes)),
        Err(err) if err.is_instance_of::<PyUnicodeEncodeError>(py) => Err(Stop::NotMine),
        Err(err) => Err(Stop::Raised(err)),
    }
}

/// Truncates `text` to at most `max_chars` Unicode code points.
pub fn truncate_chars(text: &str, max_chars: usize) -> &str {
    if text.len() <= max_chars {
        return text;
    }
    match text.char_indices().nth(max_chars) {
        Some((byte_idx, _)) => text.get(..byte_idx).unwrap_or(text),
        None => text,
    }
}

/// Writes XML-escaped element text in lxml or ElementTree style.
pub fn write_escaped(out: &mut Vec<u8>, text: &str, lxml: bool) -> Found<()> {
    if lxml {
        write_escaped_lxml(out, text)
    } else {
        write_escaped_etree(out, text)
    }
}

fn write_escaped_lxml(out: &mut Vec<u8>, text: &str) -> Found<()> {
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b < 0x80 {
            let replacement: Option<&[u8]> = match b {
                b'&' => Some(b"&amp;"),
                b'<' => Some(b"&lt;"),
                b'>' => Some(b"&gt;"),
                b'\r' => Some(b"&#13;"),
                0x00..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F => return Err(Stop::NotMine),
                _ => None,
            };
            if let Some(esc) = replacement {
                if let Some(chunk) = bytes.get(start..i) {
                    out.extend_from_slice(chunk);
                }
                out.extend_from_slice(esc);
                i += 1;
                start = i;
            } else {
                i += 1;
            }
        } else {
            if let Some(chunk) = bytes.get(start..i) {
                out.extend_from_slice(chunk);
            }
            let Some(ch) = text.get(i..).and_then(|s| s.chars().next()) else {
                return Err(Stop::NotMine);
            };
            if matches!(ch, '\u{FFFE}' | '\u{FFFF}') {
                return Err(Stop::NotMine);
            }
            out.extend_from_slice(b"&#");
            write_decimal_u64(out, u64::from(u32::from(ch)));
            out.push(b';');
            i += ch.len_utf8();
            start = i;
        }
    }
    if let Some(tail) = bytes.get(start..) {
        out.extend_from_slice(tail);
    }
    Ok(())
}

fn write_escaped_etree(out: &mut Vec<u8>, text: &str) -> Found<()> {
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let replacement: Option<&[u8]> = match b {
            b'&' => Some(b"&amp;"),
            b'<' => Some(b"&lt;"),
            b'>' => Some(b"&gt;"),
            0x00..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F => return Err(Stop::NotMine),
            0xEF if matches!(
                i.checked_add(3).and_then(|end| bytes.get(i..end)),
                Some(&[0xEF, 0xBF, 0xBE | 0xBF])
            ) =>
            {
                return Err(Stop::NotMine);
            }
            _ => None,
        };
        if let Some(esc) = replacement {
            if let Some(chunk) = bytes.get(start..i) {
                out.extend_from_slice(chunk);
            }
            out.extend_from_slice(esc);
            i += 1;
            start = i;
        } else {
            i += 1;
        }
    }
    if let Some(tail) = bytes.get(start..) {
        out.extend_from_slice(tail);
    }
    Ok(())
}

fn is_py_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | '\u{001C}'..='\u{0020}'
            | '\u{0085}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
    )
}

/// Whether a `<t>` element needs `xml:space="preserve"`.
pub fn preserve_space(text: &str, lxml: bool) -> bool {
    let has_edge = text.chars().next().is_some_and(is_py_whitespace)
        || text.chars().next_back().is_some_and(is_py_whitespace);
    if !has_edge {
        return false;
    }
    lxml || text.chars().any(|c| !is_py_whitespace(c))
}

/// Whether `name` is a safe plain ASCII XML attribute name.
pub fn is_plain_attr_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes.get(1..).is_some_and(|rest| {
        rest.iter()
            .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    })
}

/// Whether `value` is printable ASCII containing none of `&`, `<`, `>`, or `"`.
pub fn is_plain_attr_value(value: &str) -> bool {
    value
        .bytes()
        .all(|b| (0x20..=0x7E).contains(&b) && !matches!(b, b'&' | b'<' | b'>' | b'"'))
}
