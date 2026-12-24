//! What Python says about characters, asked once for each group of 256.

use std::collections::HashMap;
use std::sync::OnceLock;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::text::Decline;

const WORD: u8 = 1;
const SPACE: u8 = 2;
const DIGIT: u8 = 4;
const ODD: u8 = 8;
const SIGMA: char = '\u{3a3}';

type Page = [u8; 256];

static PAGES: [OnceLock<Box<Page>>; 0x1100] = [const { OnceLock::new() }; 0x1100];

/// Asks Python about the characters of a text. This has to come before any other function sees the text.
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
        for (method, bit) in [("isalnum", WORD), ("isspace", SPACE), ("isdecimal", DIGIT)] {
            if text.call_method0(method)?.is_truthy()? {
                *class |= bit;
            }
        }
        let lower: String = text.call_method0("lower")?.extract()?;
        if letter == SIGMA || !letter.to_lowercase().eq(lower.chars()) {
            *class |= ODD;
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
    match letter {
        '\t'..='\r' | '\x1c'..=' ' => true,
        letter if letter.is_ascii() => false,
        letter => class(letter) & SPACE != 0,
    }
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

/// `str.lower`.
pub fn lower(text: &str) -> Result<String, Decline> {
    if text.is_ascii() {
        return Ok(text.to_ascii_lowercase());
    }
    if text
        .chars()
        .any(|letter| !letter.is_ascii() && class(letter) & ODD != 0)
    {
        return Err(Decline);
    }
    Ok(text.chars().flat_map(char::to_lowercase).collect())
}

static NAMES: OnceLock<HashMap<u32, String>> = OnceLock::new();

/// Loads the names of entities. Texts without other letters than those of ASCII do not need it.
pub fn prepare_names(py: Python<'_>) -> PyResult<()> {
    if NAMES.get().is_none() {
        let names = py
            .import("html.entities")?
            .getattr("codepoint2name")?
            .extract()?;
        NAMES.get_or_init(|| names);
    }
    Ok(())
}

/// `codepoint2name`.
pub fn entity_name(letter: char) -> Result<Option<&'static str>, Decline> {
    match letter {
        '"' => Ok(Some("quot")),
        '&' => Ok(Some("amp")),
        '<' => Ok(Some("lt")),
        '>' => Ok(Some("gt")),
        letter if letter.is_ascii() => Ok(None),
        letter => Ok(NAMES
            .get()
            .ok_or(Decline)?
            .get(&(letter as u32))
            .map(String::as_str)),
    }
}
