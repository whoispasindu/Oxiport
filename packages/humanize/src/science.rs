//! Powers of ten and metric prefixes.

use std::fmt::Write;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::fixed::Fixed;
use crate::input::{EXACT, Number, count, number, number_or_text, plain_text, text_of};
use crate::line::Line;
use crate::logs::Powers;
use crate::stop::{Outcome, Stop};

const MOST_DECIMALS: u32 = 50;
const MOST_DIGITS: u32 = 15;
const SMALLEST: i32 = -30;
const LARGEST: i32 = 33;
const LARGE: [&str; 10] = ["k", "M", "G", "T", "P", "E", "Z", "Y", "R", "Q"];
const SMALL: [&str; 10] = ["m", "μ", "n", "p", "f", "a", "z", "y", "r", "q"];

/// The powers of ten, and the numbers that Python divides by for each prefix.
pub struct Scale {
    powers: Powers,
    divisors: Vec<f64>,
}

impl Scale {
    /// Asks Python for its logarithms and powers.
    pub fn new(py: Python<'_>) -> PyResult<Self> {
        let ten = 10i32.into_pyobject(py)?;
        let divisor = |step: i32| ten.pow(step * 3, py.None())?.extract();
        Ok(Self {
            powers: Powers::of_ten(py, SMALLEST - 1, LARGEST)?,
            divisors: (SMALLEST / 3..=LARGEST / 3)
                .map(divisor)
                .collect::<PyResult<_>>()?,
        })
    }

    fn divisor(&self, exponent: i32) -> Outcome<f64> {
        let index = usize::try_from(exponent.div_euclid(3) - SMALLEST / 3).ok();
        index
            .and_then(|index| self.divisors.get(index))
            .copied()
            .ok_or(Stop::LeaveToPython)
    }
}

fn power(value: f64, decimals: u32, raised: &Bound<'_, PyDict>) -> Outcome<Line> {
    let mut out = Line::new();
    let mut digits = Line::new();
    write!(digits, "{value:.*e}", decimals as usize).map_err(|_| Stop::LeaveToPython)?;
    let (digits, exponent) = digits.read()?.split_once('e').ok_or(Stop::LeaveToPython)?;
    out.push(digits);
    out.push(" x 10");
    for digit in exponent.bytes() {
        let found = raised.get_item(digit)?.ok_or(Stop::LeaveToPython)?;
        out.push(&text_of(plain_text(&found)?)?);
    }
    Ok(out)
}

/// `scientific`.
pub fn raise<'py>(
    value: &Bound<'py, PyAny>,
    decimals: &Bound<'py, PyAny>,
    raised: &Bound<'py, PyDict>,
) -> Outcome<Bound<'py, PyString>> {
    let number = number_or_text(value)?.to_float();
    power(number, count(decimals, MOST_DECIMALS)?, raised)?.finish(value.py())
}

fn decimals(precision: u32, exponent: i32) -> u32 {
    precision.saturating_sub(exponent.rem_euclid(3) as u32 + 1)
}

fn prefix(exponent: i32) -> &'static str {
    let names = if exponent < 0 { &SMALL } else { &LARGE };
    let index = if exponent < 0 {
        (-exponent - 1) / 3
    } else {
        exponent / 3 - 1
    };
    usize::try_from(index)
        .ok()
        .and_then(|index| names.get(index))
        .copied()
        .unwrap_or_default()
}

/// `metric`.
pub fn prefixed<'py>(
    value: &Bound<'py, PyAny>,
    unit: &Bound<'py, PyAny>,
    precision: &Bound<'py, PyAny>,
    scale: &Scale,
    raised: &Bound<'py, PyDict>,
) -> Outcome<Bound<'py, PyString>> {
    let number = number(value)?;
    if matches!(number, Number::Whole(whole) if whole.unsigned_abs() > EXACT) {
        return Err(Stop::LeaveToPython);
    }
    let mut number = number.to_float();
    let unit = text_of(plain_text(unit)?)?;
    let precision = count(precision, MOST_DIGITS)?;
    let mut exponent = if number == 0.0 {
        0
    } else {
        scale.powers.exponent(number.abs())?
    };
    if !(SMALLEST..LARGEST).contains(&exponent) {
        let decimals = precision.checked_sub(1).ok_or(Stop::LeaveToPython)?;
        let mut out = power(number, decimals, raised)?;
        out.push(&unit);
        return out.finish(value.py());
    }
    number /= scale.divisor(exponent)?;
    let mut written =
        Fixed::round(number, decimals(precision, exponent)).ok_or(Stop::LeaveToPython)?;
    if exponent < 30 && written.reaches(10u128.pow(exponent.rem_euclid(3) as u32 + 1)) {
        exponent += 1;
        if exponent.rem_euclid(3) == 0 {
            number /= 1000.0;
        }
        written = Fixed::round(number, decimals(precision, exponent)).ok_or(Stop::LeaveToPython)?;
    }
    let prefix = prefix(exponent);
    let mut out = written.to_line();
    if !(unit.is_empty() && prefix.is_empty() || matches!(&*unit, "°" | "′" | "″")) {
        out.push(" ");
    }
    out.push(prefix);
    out.push(&unit);
    out.finish(value.py())
}
