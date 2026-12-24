//! What Python says about characters.

use std::sync::OnceLock;

use pyo3::prelude::*;
use pyo3::types::PyString;

const WORD: u8 = 1;
const DIGIT: u8 = 2;

type Page = [u8; 256];

static PAGES: [OnceLock<Box<Page>>; 0x1100] = [const { OnceLock::new() }; 0x1100];

/// Asks Python about the characters of a text. This has to come before `is_word` and `is_digit` see them.
pub fn prepare(py: Python<'_>, text: &str) -> PyResult<()> {
    if text.is_ascii() {
        return Ok(());
    }
    let mut last = usize::MAX;
    for letter in text.chars().filter(|letter| !letter.is_ascii()) {
        let number = letter as usize >> 8;
        if number == last {
            continue;
        }
        last = number;
        if let Some(page) = PAGES.get(number)
            && page.get().is_none()
        {
            let loaded = load(py, number as u32)?;
            page.get_or_init(|| loaded);
        }
    }
    Ok(())
}

fn load(py: Python<'_>, number: u32) -> PyResult<Box<Page>> {
    let mut page = Box::new([0; 256]);
    for (point, class) in (number << 8..).zip(page.iter_mut()) {
        let Some(letter) = char::from_u32(point) else {
            continue;
        };
        let text = PyString::new(py, letter.encode_utf8(&mut [0; 4]));
        for (method, bit) in [("isalnum", WORD), ("isdecimal", DIGIT)] {
            if text.call_method0(method)?.is_truthy()? {
                *class |= bit;
            }
        }
    }
    Ok(page)
}

fn class(letter: char) -> u8 {
    let page = PAGES.get(letter as usize >> 8).and_then(OnceLock::get);
    page.map_or(0, |page| page[letter as usize & 0xff])
}

/// `\s` and `str.isspace`.
pub fn is_space(letter: char) -> bool {
    letter.is_whitespace() || matches!(letter, '\x1c'..='\x1f')
}

/// `\w`.
pub fn is_word(letter: char) -> bool {
    match letter {
        '_' => true,
        letter if letter.is_ascii() => letter.is_ascii_alphanumeric(),
        letter => class(letter) & WORD != 0,
    }
}

/// `\d`.
pub fn is_digit(letter: char) -> bool {
    letter.is_ascii_digit() || (!letter.is_ascii() && class(letter) & DIGIT != 0)
}

/// `[\n\r\u2028\u2029]`.
pub fn is_newline(letter: char) -> bool {
    matches!(letter, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Replaces every line break with `\n`.
pub fn unify_breaks(text: String) -> String {
    if !text.contains(['\r', '\u{2028}', '\u{2029}']) {
        return text;
    }
    let mut result = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter == '\r' {
            letters.next_if_eq(&'\n');
        }
        result.push(if is_newline(letter) { '\n' } else { letter });
    }
    result
}
