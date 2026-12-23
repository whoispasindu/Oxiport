//! Arguments that Rust handles: ordinary whole numbers, finite floats and plain text with such a number.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyFloat, PyInt, PyString};

use crate::stop::{Outcome, Stop};

const LONGEST_WHOLE: usize = 18;
const LONGEST_REAL: usize = 40;

/// Whole numbers up to here are exact as floats.
pub const EXACT: u64 = 1 << 53;

/// A number of an ordinary size.
#[derive(Clone, Copy)]
pub enum Number {
    Whole(i64),
    Real(f64),
}

impl Number {
    /// What `float()` makes of it.
    pub fn to_float(self) -> f64 {
        match self {
            Self::Whole(value) => value as f64,
            Self::Real(value) => value,
        }
    }

    /// What `int()` makes of it.
    pub fn truncate(self) -> Outcome<i64> {
        match self {
            Self::Whole(value) => Ok(value),
            Self::Real(value) if value.abs() < 9e18 => Ok(value as i64),
            Self::Real(_) => Err(Stop::LeaveToPython),
        }
    }
}

/// Reads a number in plain digits, with an optional minus sign and decimals.
pub fn read_number(text: &str) -> Outcome<Number> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_whole = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let number = match digits.split_once('.') {
        None if is_whole(digits) && digits.len() <= LONGEST_WHOLE => {
            text.parse().ok().map(Number::Whole)
        }
        Some((whole, decimals))
            if is_whole(whole) && is_whole(decimals) && text.len() <= LONGEST_REAL =>
        {
            text.parse().ok().map(Number::Real)
        }
        _ => None,
    };
    match number {
        Some(Number::Whole(0)) if digits.len() < text.len() => Err(Stop::LeaveToPython),
        number => number.ok_or(Stop::LeaveToPython),
    }
}

/// The number in an `int` or a finite `float`.
pub fn number(value: &Bound<'_, PyAny>) -> Outcome<Number> {
    if let Ok(float) = value.cast_exact::<PyFloat>() {
        let float = float.value();
        return if float.is_finite() {
            Ok(Number::Real(float))
        } else {
            Err(Stop::LeaveToPython)
        };
    }
    let whole = value
        .cast_exact::<PyInt>()
        .map_err(|_| Stop::LeaveToPython)?;
    whole
        .extract()
        .map(Number::Whole)
        .map_err(|_| Stop::LeaveToPython)
}

/// The number in an `int`, a finite `float` or a `str`.
pub fn number_or_text(value: &Bound<'_, PyAny>) -> Outcome<Number> {
    match value.cast_exact::<PyString>() {
        Ok(text) => read_number(&text_of(text)?),
        Err(_) => number(value),
    }
}

/// What `int()` makes of a value after `float()` accepted it.
pub fn whole(value: &Bound<'_, PyAny>) -> Outcome<i64> {
    match value.cast_exact::<PyString>() {
        Ok(text) => match read_number(&text_of(text)?)? {
            Number::Whole(value) => Ok(value),
            Number::Real(_) => Err(Stop::LeaveToPython),
        },
        Err(_) => number(value)?.truncate(),
    }
}

/// The contents of a Python string.
pub fn text_of<'a>(text: &'a Bound<'_, PyString>) -> Outcome<Cow<'a, str>> {
    text.to_cow().map_err(|_| Stop::LeaveToPython)
}

/// The value as a plain `str`.
pub fn plain_text<'a, 'py>(value: &'a Bound<'py, PyAny>) -> Outcome<&'a Bound<'py, PyString>> {
    value.cast_exact().map_err(|_| Stop::LeaveToPython)
}

/// The value as a plain `bool`.
pub fn flag(value: &Bound<'_, PyAny>) -> Outcome<bool> {
    value
        .cast_exact::<PyBool>()
        .map(|flag| flag.is_true())
        .map_err(|_| Stop::LeaveToPython)
}

/// The value as a small count.
pub fn count(value: &Bound<'_, PyAny>, most: u32) -> Outcome<u32> {
    match number(value)? {
        Number::Whole(count) => u32::try_from(count)
            .ok()
            .filter(|&count| count <= most)
            .ok_or(Stop::LeaveToPython),
        Number::Real(_) => Err(Stop::LeaveToPython),
    }
}
