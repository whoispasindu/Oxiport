//! Functions that take text.

use pyo3::prelude::*;

use super::{characters, truth};
use crate::check::possible_length;
use crate::metadata::{Kind, State};
use crate::number::optional_string;
use crate::parse;
use crate::stop::{Step, Stop, answer};

/// Parse a string and return a `PhoneNumber`.
#[pyfunction]
#[pyo3(name = "parse")]
pub fn parse_number<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
    region: &Bound<'py, PyAny>,
    keep_raw_input: &Bound<'py, PyAny>,
    numobj: &Bound<'py, PyAny>,
    check_region: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let read = || {
        if !numobj.is_none() {
            return Err(Stop::Decline);
        }
        let text = characters(number)?;
        let region_name = optional_string(region)?;
        let state = State::current(py)?;
        let found = parse::parse(
            py,
            &state,
            &text,
            region_name.as_deref(),
            truth(check_region)?,
        )?;
        found.build(py, truth(keep_raw_input)?.then_some(number))
    };
    answer(py, read)
}

/// Check whether a phone number in a string is possible, given the region from which it is dialled.
#[pyfunction]
pub fn is_possible_number_string<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
    region_dialing_from: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let check = || {
        let text = characters(number)?;
        let region = optional_string(region_dialing_from)?;
        let state = State::current(py)?;
        match parse::parse(py, &state, &text, region.as_deref(), true) {
            Ok(number) => Ok(possible_length(py, &state, &number, Kind::Unknown)?.is_possible()),
            Err(Stop::Refuse(..)) => Ok(false),
            Err(stop) => Err(stop),
        }
    };
    answer(py, check)
}

/// Check whether a number has letters in it, such as 1-800-FLOWERS.
#[pyfunction]
pub fn is_alpha_number<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let check = || {
        let text = characters(number)?;
        if text.len() > 250 || !parse::is_viable(&text)? {
            return Ok(false);
        }
        Ok(parse::has_letters(parse::split_extension(&text)?.0))
    };
    answer(py, check)
}

/// Turn all digits into ASCII digits, and drop everything else unless `keep_non_digits` is set.
#[pyfunction]
pub fn normalize_digits_only<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
    keep_non_digits: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let convert = || -> Step<String> {
        let text = characters(number)?;
        if truth(keep_non_digits)? {
            return Ok(parse::digits_and_others(&text));
        }
        String::from_utf8(parse::digits_only(&text)).map_err(|_| Stop::Decline)
    };
    answer(py, convert)
}

/// Drop all characters that cannot be dialled on a mobile phone's keypad.
#[pyfunction]
pub fn normalize_diallable_chars_only<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    answer(py, || {
        characters(number).map(|text| parse::diallable(&text))
    })
}

/// Turn letters into the digits of their keys, and keep the formatting.
#[pyfunction]
pub fn convert_alpha_characters_in_number<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    answer(py, || {
        characters(number).map(|text| parse::convert_letters(&text))
    })
}
