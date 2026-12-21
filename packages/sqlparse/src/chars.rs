//! Character groups as Python's `re` module sees them, from the running Python's Unicode version.

use std::sync::OnceLock;

use pyo3::prelude::*;
use pyo3::types::PyString;

const WORD: u8 = 1;
const DECIMAL: u8 = 2;
const PAGE: usize = 256;
const PAGES: usize = 0x11_0000 / PAGE;

static FLAGS: [OnceLock<Box<[u8]>>; PAGES] = [const { OnceLock::new() }; PAGES];

/// Ask Python about the characters of a text, so that the other functions know them.
pub fn prepare(text: &Bound<'_, PyString>, content: &str) -> PyResult<()> {
    if content.is_ascii() {
        return Ok(());
    }
    for ch in content.chars().filter(|ch| !ch.is_ascii()) {
        let page = ch as usize / PAGE;
        if let Some(cell) = FLAGS.get(page).filter(|cell| cell.get().is_none()) {
            let flags = read_page(text.py(), page)?;
            cell.get_or_init(|| flags);
        }
    }
    Ok(())
}

fn read_page(py: Python<'_>, page: usize) -> PyResult<Box<[u8]>> {
    let flags = |code: usize| {
        let Some(ch) = u32::try_from(code).ok().and_then(char::from_u32) else {
            return Ok(0);
        };
        let ch = PyString::new(py, ch.encode_utf8(&mut [0; 4]));
        let word = ch.call_method0("isalnum")?.is_truthy()?;
        let decimal = ch.call_method0("isdecimal")?.is_truthy()?;
        Ok((u8::from(word) * WORD) | (u8::from(decimal) * DECIMAL))
    };
    (page * PAGE..(page + 1) * PAGE).map(flags).collect()
}

fn has(ch: char, flag: u8) -> bool {
    let code = ch as usize;
    FLAGS
        .get(code / PAGE)
        .and_then(OnceLock::get)
        .and_then(|page| page.get(code % PAGE))
        .is_some_and(|flags| flags & flag != 0)
}

/// `\w`
pub fn is_word(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || !ch.is_ascii() && has(ch, WORD)
}

/// `\d`
pub fn is_decimal(ch: char) -> bool {
    ch.is_ascii_digit() || !ch.is_ascii() && has(ch, DECIMAL)
}

/// `\s`, which is also what `str.strip` removes.
pub fn is_space(ch: char) -> bool {
    matches!(ch, ' ' | '\t'..='\r' | '\x1c'..='\x1f') || !ch.is_ascii() && ch.is_whitespace()
}

/// `[A-ZÀ-Ü]` with `re.IGNORECASE`.
pub fn is_letter(ch: char) -> bool {
    ch.is_ascii_alphabetic()
        || matches!(ch, 'À'..='Ü' | 'à'..='ö' | 'ø'..='ü')
        || is_lookalike(ch)
        || ch == '\u{212b}'
}

/// Characters outside ASCII that match an ASCII letter with `re.IGNORECASE`.
pub fn is_lookalike(ch: char) -> bool {
    matches!(ch, '\u{130}' | '\u{131}' | '\u{17f}' | '\u{212a}')
}
