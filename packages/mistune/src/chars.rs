//! What Python says about characters, asked once for each group of 256.

use std::sync::OnceLock;

use pyo3::prelude::*;
use pyo3::types::PyString;

const ALNUM: u8 = 1;
const SPACE: u8 = 2;
const DECIMAL: u8 = 4;
const DIGIT: u8 = 8;

type Page = [u8; 256];

static PAGES: [OnceLock<Box<Page>>; 0x1100] = [const { OnceLock::new() }; 0x1100];

fn load(py: Python<'_>, number: u32) -> PyResult<Box<Page>> {
    let mut page = Box::new([0; 256]);
    for (point, class) in (number << 8..).zip(page.iter_mut()) {
        let Some(letter) = char::from_u32(point) else {
            continue;
        };
        let text = PyString::new(py, letter.encode_utf8(&mut [0; 4]));
        for (method, bit) in [
            ("isalnum", ALNUM),
            ("isspace", SPACE),
            ("isdecimal", DECIMAL),
            ("isdigit", DIGIT),
        ] {
            if text.call_method0(method)?.is_truthy()? {
                *class |= bit;
            }
        }
    }
    Ok(page)
}

fn class(letter: char) -> u8 {
    let number = letter as usize >> 8;
    let Some(place) = PAGES.get(number) else {
        return 0;
    };
    if place.get().is_none() {
        let Ok(loaded) = Python::attach(|py| load(py, number as u32)) else {
            return 0;
        };
        place.get_or_init(|| loaded);
    }
    let page = place.get().map(|page| page.as_slice()).unwrap_or_default();
    page.get(letter as usize & 0xff)
        .copied()
        .unwrap_or_default()
}

/// `\s` and `str.isspace`.
pub fn is_space(letter: char) -> bool {
    match letter {
        '\t'..='\r' | '\x1c'..=' ' => true,
        letter if letter.is_ascii() => false,
        letter => class(letter) & SPACE != 0,
    }
}

/// `str.isalnum`.
pub fn is_alnum(letter: char) -> bool {
    if letter.is_ascii() {
        letter.is_ascii_alphanumeric()
    } else {
        class(letter) & ALNUM != 0
    }
}

/// `\w`.
pub fn is_word(letter: char) -> bool {
    letter == '_' || is_alnum(letter)
}

/// `\d`.
pub fn is_decimal(letter: char) -> bool {
    letter.is_ascii_digit() || (!letter.is_ascii() && class(letter) & DECIMAL != 0)
}

/// `str.isdigit`.
pub fn is_digit(letter: char) -> bool {
    letter.is_ascii_digit() || (!letter.is_ascii() && class(letter) & DIGIT != 0)
}

/// Whether a byte is one of the four kinds of white space and the line breaks that links know.
pub fn is_link_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c')
}
