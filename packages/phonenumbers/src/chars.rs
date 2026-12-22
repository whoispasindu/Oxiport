//! Properties of characters, taken from the running Python so that both agree on every Unicode version.

use std::sync::atomic::{AtomicU16, Ordering};

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyString;

const KNOWN: u16 = 1;
const DECIMAL: u16 = 1 << 1;
const WORD: u16 = 1 << 2;
const SPACE: u16 = 1 << 3;
const LETTER_OR_MARK: u16 = 1 << 4;
const CURRENCY: u16 = 1 << 5;
const DIGIT: u16 = 1 << 6;
const VALUE_SHIFT: u32 = 8;

static TABLE: [AtomicU16; 0x11_0000] = [const { AtomicU16::new(0) }; 0x11_0000];

/// What Python says about one character.
#[derive(Clone, Copy, Debug)]
pub struct Info(u16);

impl Info {
    /// Whether `\d` matches it.
    pub fn is_decimal(self) -> bool {
        self.0 & DECIMAL != 0
    }

    /// Whether `\w` matches it.
    pub fn is_word(self) -> bool {
        self.0 & WORD != 0
    }

    /// Whether `\s` matches it.
    pub fn is_space(self) -> bool {
        self.0 & SPACE != 0
    }

    /// Whether it is a letter or a mark that takes no space.
    pub fn is_letter_or_mark(self) -> bool {
        self.0 & LETTER_OR_MARK != 0
    }

    /// Whether it is a currency symbol.
    pub fn is_currency(self) -> bool {
        self.0 & CURRENCY != 0
    }

    /// Its value as a digit, which also exists for characters such as superscripts.
    pub fn digit(self) -> Option<u8> {
        (self.0 & DIGIT != 0).then_some((self.0 >> VALUE_SHIFT) as u8)
    }
}

/// Look up a character. Those outside ASCII must have been given to [`learn`] before.
pub fn info(c: char) -> Info {
    let bits = match c {
        '0'..='9' => {
            return Info(KNOWN | DECIMAL | WORD | DIGIT | ((c as u16 - 48) << VALUE_SHIFT));
        }
        'a'..='z' | 'A'..='Z' => KNOWN | WORD | LETTER_OR_MARK,
        '_' => KNOWN | WORD,
        '\t'..='\r' | '\x1c'..=' ' => KNOWN | SPACE,
        '$' => KNOWN | CURRENCY,
        _ if c.is_ascii() => KNOWN,
        _ => TABLE
            .get(c as usize)
            .map_or(0, |bits| bits.load(Ordering::Relaxed)),
    };
    Info(bits)
}

/// Ask Python about the characters of a text that were not seen before.
pub fn learn(py: Python<'_>, text: &str) -> PyResult<()> {
    if text.is_ascii() {
        return Ok(());
    }
    for c in text.chars().filter(|c| !c.is_ascii()) {
        if let Some(entry) = TABLE.get(c as usize)
            && entry.load(Ordering::Relaxed) == 0
        {
            entry.store(ask(py, c)?, Ordering::Relaxed);
        }
    }
    Ok(())
}

fn ask(py: Python<'_>, c: char) -> PyResult<u16> {
    static CATEGORY: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    static DIGIT_VALUE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let text = PyString::new(py, c.encode_utf8(&mut [0; 4]));
    let category: String = CATEGORY
        .import(py, "unicodedata", "category")?
        .call1((&text,))?
        .extract()?;
    let digit: i32 = DIGIT_VALUE
        .import(py, "unicodedata", "digit")?
        .call1((&text, -1))?
        .extract()?;
    let is = |name: &str| text.call_method0(name)?.is_truthy();
    let mut bits = KNOWN;
    for (flag, holds) in [
        (DECIMAL, is("isdecimal")?),
        (WORD, is("isalnum")?),
        (SPACE, is("isspace")?),
        (
            LETTER_OR_MARK,
            category.starts_with('L') || category == "Mn",
        ),
        (CURRENCY, category == "Sc"),
    ] {
        bits |= if holds { flag } else { 0 };
    }
    if let Ok(value) = u16::try_from(digit) {
        bits |= DIGIT | (value << VALUE_SHIFT);
    }
    Ok(bits)
}

/// Whether the original counts it as punctuation inside a phone number.
pub fn is_punctuation(c: char) -> bool {
    matches!(
        c,
        '-' | 'x' | ' ' | '(' | ')' | '.' | '[' | ']' | '/' | '~'
            | '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{30fc}' | '\u{ff0d}'..='\u{ff0f}'
            | '\u{a0}' | '\u{ad}' | '\u{200b}' | '\u{2060}' | '\u{3000}' | '\u{ff08}' | '\u{ff09}'
            | '\u{ff3b}' | '\u{ff3d}' | '\u{2053}' | '\u{223c}' | '\u{ff5e}'
    )
}

/// Whether it is one of the plus signs that can start a number.
pub fn is_plus(c: char) -> bool {
    matches!(c, '+' | '\u{ff0b}')
}
