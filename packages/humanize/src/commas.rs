//! Large numbers with a mark after every three digits.

use std::fmt::Write;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::fixed::{Fixed, MOST_PLACES, whole};
use crate::input::{Number, count, number, plain_text, read_number, text_of};
use crate::line::Line;
use crate::stop::{Outcome, Stop};
use crate::tongue::{Marks, Place};

/// A number that is written with plain digits and a point, with the marks added.
pub fn group(written: &Line, marks: Marks) -> Outcome<Line> {
    let written = written.read()?;
    let (sign, digits) = written
        .strip_prefix('-')
        .map_or(("", written), |digits| ("-", digits));
    let (whole, decimals) = digits
        .split_once('.')
        .map_or((digits, None), |(whole, rest)| (whole, Some(rest)));
    let mut out = Line::new();
    out.push(sign);
    let (first, mut rest) = whole.split_at((whole.len() + 2) % 3 + 1);
    out.push(first);
    while let Some((group, others)) = rest.split_at_checked(3) {
        out.push_char(marks.thousands);
        out.push(group);
        rest = others;
    }
    if let Some(decimals) = decimals {
        out.push_char(marks.decimal);
        out.push(decimals);
    }
    Ok(out)
}

/// As few digits as Python needs to tell the number apart. If two are equally close, it takes the even one.
fn shortest(value: f64) -> Outcome<Line> {
    let size = value.abs();
    if size != 0.0 && !(1e-4..1e16).contains(&size) {
        return Err(Stop::LeaveToPython);
    }
    let mut digits = Line::new();
    write!(digits, "{value:?}").map_err(|_| Stop::LeaveToPython)?;
    let places = digits
        .read()?
        .split_once('.')
        .map_or(0, |(_, decimals)| decimals.len());
    Ok(Fixed::round(value, places as u32)
        .ok_or(Stop::LeaveToPython)?
        .to_line())
}

fn read(value: &Bound<'_, PyAny>, marks: Marks) -> Outcome<Number> {
    let Ok(text) = plain_text(value) else {
        return number(value);
    };
    let text = text_of(text)?;
    let mut plain = Line::new();
    for letter in text.chars() {
        match letter {
            _ if letter == marks.thousands => {}
            _ if letter == marks.decimal => plain.push("."),
            _ => plain.push_char(letter),
        }
    }
    read_number(plain.read()?)
}

/// `intcomma`.
pub fn separate<'py>(
    value: &Bound<'py, PyAny>,
    places: &Bound<'py, PyAny>,
    place: &Place<'py>,
) -> Outcome<Bound<'py, PyString>> {
    let marks = place.marks()?;
    let number = read(value, marks)?;
    let written = match number {
        _ if !places.is_none() => {
            let places = count(places, MOST_PLACES)?;
            Fixed::round(number.to_float(), places)
                .ok_or(Stop::LeaveToPython)?
                .to_line()
        }
        Number::Whole(value) => whole(value),
        Number::Real(value) => shortest(value)?,
    };
    group(&written, marks)?.finish(place.py)
}
