//! Kinds of characters, and the text functions of the library.

use std::cell::RefCell;
use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

use crate::config::{Outcome, Stop};

/// A part of a text. Ends outside of it or inside a character give nothing.
pub fn cut(text: &str, from: usize, to: usize) -> &str {
    text.get(from..to.min(text.len())).unwrap_or("")
}

/// The byte at a position, or 0 past the end.
pub fn byte(text: &str, pos: usize) -> u8 {
    text.as_bytes().get(pos).copied().unwrap_or(0)
}

pub fn char_at(text: &str, pos: usize) -> Option<char> {
    text.get(pos..).and_then(|rest| rest.chars().next())
}

pub fn char_before(text: &str, pos: usize) -> Option<char> {
    text.get(..pos).and_then(|head| head.chars().next_back())
}

pub fn is_space(value: u8) -> bool {
    value == b' ' || value == b'\t'
}

/// Where the run of one byte that starts at `pos` ends.
pub fn skip_byte(text: &str, mut pos: usize, value: u8) -> usize {
    while text.as_bytes().get(pos) == Some(&value) {
        pos += 1;
    }
    pos
}

pub fn skip_spaces(text: &str, mut pos: usize) -> usize {
    while is_space(byte(text, pos)) {
        pos += 1;
    }
    pos
}

/// Whitespace as `markdown-it` sees it.
pub fn is_md_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

/// What `str.strip` with the characters that JavaScript trims removes.
pub fn is_trim_char(c: char) -> bool {
    is_md_whitespace(c) || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Whitespace as `str.isspace` and `\s` in Python see it.
pub fn is_python_space(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')
}

pub fn md_trim(text: &str) -> &str {
    text.trim_matches(is_trim_char)
}

pub fn ascii_trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r'])
}

/// Punctuation or a symbol, as the Unicode data of the running Python says.
pub fn is_punct(c: char) -> Outcome<bool> {
    if c.is_ascii() {
        return Ok(c.is_ascii_punctuation());
    }
    thread_local! {
        static KNOWN: RefCell<HashMap<char, bool>> = RefCell::default();
    }
    if let Some(found) = KNOWN.with_borrow(|known| known.get(&c).copied()) {
        return Ok(found);
    }
    let found = Python::attach(|py| -> PyResult<bool> {
        static CATEGORY: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let category = CATEGORY.import(py, "unicodedata", "category")?;
        let name: String = category.call1((c,))?.extract()?;
        Ok(name.starts_with(['P', 'S']))
    })?;
    KNOWN.with_borrow_mut(|known| known.insert(c, found));
    Ok(found)
}

/// The entity table of the library, which programs can add to.
fn entities(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static TABLE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    Ok(TABLE
        .import(py, "oxiport_markdown_it.common.entities", "entities")?
        .clone())
}

/// What an entity name stands for.
pub fn entity(name: &str) -> Outcome<Option<String>> {
    Python::attach(|py| {
        let value = entities(py)?.call_method1("get", (name,))?;
        if value.is_none() {
            return Ok(None);
        }
        value.extract().map(Some).map_err(|_| Stop::Decline)
    })
}

/// Characters that may follow a backslash.
pub fn is_escapable(c: u8) -> bool {
    c.is_ascii_punctuation()
}

pub fn is_valid_entity_code(code: u32) -> bool {
    !(matches!(code, 0xd800..=0xdfff | 0xfdd0..=0xfdef | 0..=8 | 0xb | 0xe..=0x1f | 0x7f..=0x9f)
        || code & 0xffff >= 0xfffe
        || code > 0x10ffff)
}

/// The letters that `[a-z]` matches in Python when case is ignored.
pub fn is_letter_ignoring_case(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c, '\u{130}' | '\u{131}' | '\u{17f}' | '\u{212a}')
}

fn numbered(name: &str) -> Option<char> {
    let digits = name.strip_prefix('#')?;
    let (digits, radix) = match digits.strip_prefix(['x', 'X']) {
        Some(hex) => (hex, 16),
        None => (digits, 10),
    };
    if digits.is_empty() || digits.len() > 8 || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    let code = u32::from_str_radix(digits, radix).ok()?;
    char::from_u32(code).filter(|_| is_valid_entity_code(code))
}

/// The length of `&name;` at the start of a text, where the name fits the pattern of `unescapeAll`.
fn entity_end(text: &str) -> Option<usize> {
    let mut chars = text.char_indices();
    if chars.next()?.1 != '&' {
        return None;
    }
    for (count, (at, c)) in chars.enumerate() {
        match c {
            ';' if count >= 2 => return Some(at + 1),
            _ if count >= 32 => return None,
            '#' if count == 0 => {}
            _ if is_letter_ignoring_case(c) => {}
            _ if count > 0 && c.is_ascii_digit() => {}
            _ => return None,
        }
    }
    None
}

/// Takes away backslash escapes and reads entities, as `unescapeAll` does.
pub fn unescape_all(text: &str) -> Outcome<String> {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    let mut pos = 0;
    while let Some(found) = text.get(pos..).and_then(|rest| rest.find(['\\', '&'])) {
        let at = pos + found;
        pos = at + 1;
        if byte(text, at) == b'\\' {
            if is_escapable(byte(text, at + 1)) {
                out.push_str(cut(text, done, at));
                done = at + 1;
                pos = at + 2;
            }
            continue;
        }
        let Some(length) = entity_end(cut(text, at, text.len())) else {
            continue;
        };
        let name = cut(text, at + 1, at + length - 1);
        let value = match entity(name)? {
            Some(value) => Some(value),
            None => numbered(name).map(String::from),
        };
        pos = at + length;
        if let Some(value) = value {
            out.push_str(cut(text, done, at));
            out.push_str(&value);
            done = pos;
        }
    }
    out.push_str(cut(text, done, text.len()));
    Ok(out)
}

pub fn escape_html(text: &str, out: &mut String) {
    let mut done = 0;
    for (at, found) in text.match_indices(['&', '<', '>', '"']) {
        out.push_str(cut(text, done, at));
        out.push_str(match found {
            "&" => "&amp;",
            "<" => "&lt;",
            ">" => "&gt;",
            _ => "&quot;",
        });
        done = at + 1;
    }
    out.push_str(cut(text, done, text.len()));
}

fn lower_upper(text: &str) -> PyResult<String> {
    Python::attach(|py| {
        pyo3::types::PyString::new(py, text)
            .call_method0("lower")?
            .call_method0("upper")?
            .extract()
    })
}

/// The form in which reference labels are compared.
pub fn normalize_reference(label: &str) -> Outcome<String> {
    let mut out = String::with_capacity(label.len());
    for part in md_trim(label).split(is_trim_char).filter(|p| !p.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(part);
    }
    if out.is_ascii() {
        out.make_ascii_uppercase();
        return Ok(out);
    }
    Ok(lower_upper(&out)?)
}
