//! Numbers as fractions with a small denominator.

use std::fmt::Write;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::input::{EXACT, number_or_text};
use crate::line::Line;
use crate::stop::{Outcome, Stop};

const LARGEST_DENOMINATOR: i128 = 1000;
const MOST_HALVINGS: i32 = 100;

/// The exact fraction behind a float between 0 and 1, in lowest terms.
fn exact(value: f64) -> Outcome<(i128, i128)> {
    if value == 0.0 {
        return Ok((0, 1));
    }
    let bits = value.to_bits();
    let mantissa = (bits & ((1 << 52) - 1) | 1 << 52) as i128;
    let halvings = 1075 - (bits >> 52 & 0x7ff) as i32 - mantissa.trailing_zeros() as i32;
    if !(0..=MOST_HALVINGS).contains(&halvings) {
        return Err(Stop::LeaveToPython);
    }
    Ok((mantissa >> mantissa.trailing_zeros(), 1 << halvings))
}

/// The closest fraction with a denominator of at most 1000, as `Fraction.limit_denominator` finds it.
fn simplify(numerator: i128, denominator: i128) -> (i128, i128) {
    if denominator <= LARGEST_DENOMINATOR {
        return (numerator, denominator);
    }
    let (mut before, mut last) = ((0, 1), (1, 0));
    let (mut rest, mut divisor) = (numerator, denominator);
    loop {
        let quotient = rest / divisor;
        let size = before.1 + quotient * last.1;
        if size > LARGEST_DENOMINATOR {
            break;
        }
        (before, last) = (last, (before.0 + quotient * last.0, size));
        (rest, divisor) = (divisor, rest - quotient * divisor);
    }
    let steps = (LARGEST_DENOMINATOR - before.1) / last.1;
    if 2 * divisor * (before.1 + steps * last.1) <= denominator {
        last
    } else {
        (before.0 + steps * last.0, before.1 + steps * last.1)
    }
}

/// `fractional`.
pub fn split<'py>(value: &Bound<'py, PyAny>) -> Outcome<Bound<'py, PyString>> {
    let number = number_or_text(value)?.to_float();
    if number.abs() >= EXACT as f64 {
        return Err(Stop::LeaveToPython);
    }
    let (numerator, denominator) = exact(number.fract().abs())?;
    let (numerator, denominator) = simplify(numerator, denominator);
    let whole = number.trunc().abs() as i128;
    let sign = if number < 0.0 && (whole > 0 || numerator > 0) {
        "-"
    } else {
        ""
    };
    let mut out = Line::new();
    let written = match (whole, denominator) {
        (_, 1) => write!(out, "{sign}{}", whole + numerator),
        (0, _) => write!(out, "{sign}{numerator}/{denominator}"),
        _ => write!(out, "{sign}{whole} {numerator}/{denominator}"),
    };
    written.map_err(|_| Stop::LeaveToPython)?;
    out.finish(value.py())
}
