//! Whole numbers in words.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyString, PyTuple};

use crate::fixed::{Style, whole as write_whole};
use crate::input::{EXACT, plain_text, text_of, whole};
use crate::line::Line;
use crate::stop::{Outcome, Stop};
use crate::tongue::{Place, Tongue};

const NAMED_POWERS: usize = 12;

fn entry<'py>(table: &Bound<'py, PyAny>, index: usize) -> Outcome<Bound<'py, PyAny>> {
    let table = table
        .cast_exact::<PyTuple>()
        .map_err(|_| Stop::LeaveToPython)?;
    table.get_item(index).map_err(|_| Stop::LeaveToPython)
}

/// `ordinal`.
pub fn rank<'py>(
    value: &Bound<'py, PyAny>,
    gender: &Bound<'py, PyAny>,
    suffixes: &Bound<'py, PyDict>,
    tongue: &Tongue<'py>,
) -> Outcome<Bound<'py, PyString>> {
    let py = value.py();
    let number = whole(value)?;
    let is_male = text_of(plain_text(gender)?)? == "male";
    let gender = if is_male {
        intern!(py, "male")
    } else {
        intern!(py, "female")
    };
    let digit = if matches!(number.rem_euclid(100), 11..=13) {
        0
    } else {
        number.rem_euclid(10)
    };
    let suffix = entry(
        &suffixes.get_item(gender)?.ok_or(Stop::LeaveToPython)?,
        digit as usize,
    )?;
    if suffix.len()? != 2 {
        return Err(Stop::LeaveToPython);
    }
    let ending = tongue.string_in_context(
        plain_text(&entry(&suffix, 0)?)?,
        plain_text(&entry(&suffix, 1)?)?,
    )?;
    let mut out = write_whole(number);
    out.push(&text_of(&ending)?);
    out.finish(py)
}

/// `apnumber`.
pub fn spell<'py>(
    value: &Bound<'py, PyAny>,
    words: &Bound<'py, PyAny>,
    tongue: &Tongue<'py>,
) -> Outcome<Bound<'py, PyString>> {
    let number = whole(value)?;
    if !(0..10).contains(&number) {
        return write_whole(number).finish(value.py());
    }
    tongue.string(plain_text(&entry(words, number as usize)?)?)
}

fn divide(value: u64, power: u64) -> f64 {
    if value <= EXACT {
        return value as f64 / power as f64;
    }
    let (value, power) = (u128::from(value) << 64, u128::from(power));
    let is_inexact = !value.is_multiple_of(power);
    ((value / power) | u128::from(is_inexact)) as f64 / 2f64.powi(64)
}

/// The tables of `intword`: the powers of ten and their names.
pub struct Names<'py> {
    pub powers: Bound<'py, PyList>,
    pub words: Bound<'py, PyAny>,
}

impl Names<'_> {
    fn has_power(&self, index: usize, power: f64) -> Outcome<bool> {
        let found = self
            .powers
            .get_item(index)?
            .cast_into_exact::<PyInt>()
            .map_err(|_| Stop::LeaveToPython)?;
        Ok(found.extract::<f64>()? == power)
    }

    fn write_word(
        &self,
        index: usize,
        count: i64,
        tongue: &Tongue<'_>,
        out: &mut Line,
    ) -> Outcome<()> {
        let names = entry(&self.words, index)?;
        let (one, many) = (entry(&names, 0)?, entry(&names, 1)?);
        let (one, many) = (text_of(plain_text(&one)?)?, text_of(plain_text(&many)?)?);
        tongue.plural(&one, &many, count)?.write(out)
    }
}

/// `intword`.
pub fn name<'py>(
    value: &Bound<'py, PyAny>,
    format: &Bound<'py, PyAny>,
    names: &Names<'py>,
    place: &Place<'py>,
) -> Outcome<Bound<'py, PyString>> {
    let number = whole(value)?;
    if names.powers.len() != NAMED_POWERS || !names.has_power(0, 1e3)? {
        return Err(Stop::LeaveToPython);
    }
    if number.unsigned_abs() < 1000 {
        return write_whole(number).finish(place.py);
    }
    let size = number.unsigned_abs();
    let mut index = size.ilog10() as usize / 3 - 1;
    let power = 1000u64.pow(index as u32 + 1);
    if !names.has_power(index, power as f64)? || !names.has_power(index + 1, power as f64 * 1e3)? {
        return Err(Stop::LeaveToPython);
    }
    let style = Style::read(&text_of(plain_text(format)?)?).ok_or(Stop::LeaveToPython)?;
    let mut rounded = style
        .apply(divide(size, power))
        .and_then(|short| short.to_float())
        .ok_or(Stop::LeaveToPython)?;
    if rounded == 1000.0 {
        index += 1;
        rounded = 1.0;
    }
    let written = style.apply(rounded).ok_or(Stop::LeaveToPython)?.to_line();
    let decimal_mark = place.decimal_mark()?;
    let (whole, decimals) = written
        .read()?
        .split_once('.')
        .unwrap_or((written.read()?, ""));
    let mut out = Line::new();
    if number < 0 {
        out.push("-");
    }
    out.push(whole);
    if !decimals.is_empty() {
        out.push_char(decimal_mark);
        out.push(decimals);
    }
    out.push(" ");
    names.write_word(index, rounded.ceil() as i64, &place.tongue, &mut out)?;
    out.finish(place.py)
}
