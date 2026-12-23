//! The Luhn and Verhoeff check digits.

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::engine::Answer;
use crate::numbers::whole;

/// Python can be told to refuse texts of this many digits or more.
const FEWEST_LIMITED: usize = 640;

/// The Luhn checksum of a number written in decimal digits.
fn luhn(digits: &str) -> u32 {
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(index, byte)| {
            let digit = u32::from(byte.saturating_sub(b'0'));
            match (index % 2, digit * 2) {
                (0, _) => digit,
                (_, double) => double / 10 + double % 10,
            }
        })
        .sum();
    sum % 10
}

const D: [[u8; 10]; 10] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [1, 2, 3, 4, 0, 6, 7, 8, 9, 5],
    [2, 3, 4, 0, 1, 7, 8, 9, 5, 6],
    [3, 4, 0, 1, 2, 8, 9, 5, 6, 7],
    [4, 0, 1, 2, 3, 9, 5, 6, 7, 8],
    [5, 9, 8, 7, 6, 0, 4, 3, 2, 1],
    [6, 5, 9, 8, 7, 1, 0, 4, 3, 2],
    [7, 6, 5, 9, 8, 2, 1, 0, 4, 3],
    [8, 7, 6, 5, 9, 3, 2, 1, 0, 4],
    [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
];

const P: [[u8; 10]; 8] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [1, 5, 7, 6, 2, 8, 3, 0, 9, 4],
    [5, 8, 0, 3, 7, 9, 6, 1, 4, 2],
    [8, 9, 1, 6, 0, 4, 3, 5, 2, 7],
    [9, 4, 5, 3, 1, 2, 6, 8, 7, 0],
    [4, 2, 8, 6, 5, 7, 3, 9, 0, 1],
    [2, 7, 9, 3, 8, 0, 6, 4, 1, 5],
    [7, 0, 4, 6, 9, 1, 3, 2, 5, 8],
];

const INVERSE: [u8; 10] = [0, 4, 3, 2, 1, 5, 6, 7, 8, 9];

/// The Verhoeff check digit of a text of ASCII digits.
fn verhoeff(digits: &str) -> Option<u8> {
    let mut check = 0_u8;
    for (index, byte) in digits.bytes().rev().enumerate() {
        let digit = usize::from(byte.checked_sub(b'0')?);
        let permuted = *P.get((index + 1) % 8)?.get(digit)?;
        check = *D.get(usize::from(check))?.get(usize::from(permuted))?;
    }
    INVERSE.get(usize::from(check)).copied()
}

fn natural(value: &Bound<'_, PyAny>) -> Option<String> {
    whole(value)
        .filter(|number| *number >= 0)
        .map(|number| number.to_string())
}

fn digit<'py>(py: Python<'py>, value: Option<u32>) -> Answer<'py> {
    value.map(|value| value.into_bound_py_any(py)).transpose()
}

pub fn luhn_checksum<'py>(number: &Bound<'py, PyAny>) -> Answer<'py> {
    digit(number.py(), natural(number).map(|digits| luhn(&digits)))
}

pub fn calculate_luhn<'py>(partial_number: &Bound<'py, PyAny>) -> Answer<'py> {
    let digits = match partial_number.cast_exact::<PyString>() {
        Ok(text) => text
            .to_cow()
            .ok()
            .filter(|text| {
                (1..FEWEST_LIMITED).contains(&text.len())
                    && text.bytes().all(|byte| byte.is_ascii_digit())
            })
            .map(|text| text.into_owned()),
        Err(_) => natural(partial_number),
    };
    let check = digits.map(|mut digits| {
        digits.push('0');
        (10 - luhn(&digits)) % 10
    });
    digit(partial_number.py(), check)
}

pub fn calculate_verhoeff<'py>(partial_number: &Bound<'py, PyAny>) -> Answer<'py> {
    let check = partial_number
        .cast_exact::<PyString>()
        .ok()
        .and_then(|text| verhoeff(&text.to_cow().ok()?));
    digit(partial_number.py(), check.map(u32::from))
}
