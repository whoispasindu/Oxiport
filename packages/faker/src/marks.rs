//! `numerify`, `lexify` and `hexify`: replacing placeholder characters.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::engine::{Answer, Engine};
use crate::known::Name;
use crate::rng::{Draw, Rng};

/// The placeholders of `numerify` in the order it replaces them: the lowest digit, and whether it may be left out.
const DIGITS: [(char, i64, bool); 5] = [
    ('#', 0, false),
    ('%', 1, false),
    ('$', 2, false),
    ('!', 0, true),
    ('@', 1, true),
];

/// The methods that `numerify` goes through.
pub const DIGIT_METHODS: [Name; 5] = [
    Name::Digit,
    Name::DigitNotNull,
    Name::DigitAboveTwo,
    Name::DigitOrEmpty,
    Name::DigitNotNullOrEmpty,
];

/// The methods that `bothify` goes through.
pub const BOTHIFY_METHODS: [Name; 9] = [
    Name::Lexify,
    Name::Numerify,
    Name::RandomElement,
    Name::RandomElements,
    Name::Digit,
    Name::DigitNotNull,
    Name::DigitAboveTwo,
    Name::DigitOrEmpty,
    Name::DigitNotNullOrEmpty,
];

/// `string.ascii_letters`.
pub const ASCII_LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Replace every `mark` in the text by what `draw` adds.
fn replace(
    text: &str,
    mark: char,
    mut draw: impl FnMut(&mut String) -> PyResult<()>,
) -> PyResult<String> {
    let mut result = String::with_capacity(text.len());
    for (index, part) in text.split(mark).enumerate() {
        if index > 0 {
            draw(&mut result)?;
        }
        result.push_str(part);
    }
    Ok(result)
}

/// `numerify`.
pub fn digits(rng: &Rng<'_>, text: &str) -> PyResult<String> {
    let mut result = text.to_owned();
    for (mark, low, optional) in DIGITS {
        if !result.contains(mark) {
            continue;
        }
        result = replace(&result, mark, |out| {
            if !optional || rng.between(0, 1)? == 1 {
                let digit = rng.between(low, 9)?;
                out.push(char::from(b'0' + digit as u8));
            }
            rng.py().check_signals()
        })?;
    }
    Ok(result)
}

/// `lexify` and `hexify`: each `mark` becomes a character of `letters`, which must not be empty.
pub fn letters(rng: &Rng<'_>, text: &str, mark: char, letters: &str) -> PyResult<String> {
    let letters: Vec<char> = letters.chars().collect();
    replace(text, mark, |out| {
        let index = rng.choice_index(letters.len())?;
        out.extend(letters.get(index));
        rng.py().check_signals()
    })
}

/// The text of an exact `str` without surrogates.
pub fn plain<'a>(value: &'a Bound<'_, PyAny>) -> Option<Cow<'a, str>> {
    value.cast_exact::<PyString>().ok()?.to_cow().ok()
}

pub fn numerify<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    text: &Bound<'py, PyAny>,
) -> Answer<'py> {
    let Some(text) = plain(text) else {
        return Ok(None);
    };
    let Some(rng) = engine.rng(provider, &DIGIT_METHODS, &[Draw::Randint])? else {
        return Ok(None);
    };
    Ok(Some(
        PyString::new(provider.py(), &digits(&rng, &text)?).into_any(),
    ))
}

pub fn lexify<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    text: &Bound<'py, PyAny>,
    alphabet: &Bound<'py, PyAny>,
    mark: char,
) -> Answer<'py> {
    let py = provider.py();
    let (Some(text), Some(alphabet)) = (plain(text), plain(alphabet)) else {
        return Ok(None);
    };
    if alphabet.is_empty() || !engine.known.globals(py, &[Name::Distribution])? {
        return Ok(None);
    }
    let methods = [Name::RandomElement, Name::RandomElements];
    let Some(rng) = engine.rng(provider, &methods, &[Draw::Choice])? else {
        return Ok(None);
    };
    Ok(Some(
        PyString::new(py, &letters(&rng, &text, mark, &alphabet)?).into_any(),
    ))
}
