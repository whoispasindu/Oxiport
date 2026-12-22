//! Functions that take text.

use pyo3::prelude::*;

use super::{Truth, characters};
use crate::check::possible_length;
use crate::metadata::{Kind, State};
use crate::number::optional_string;
use crate::parse;
use crate::stop::{Step, Stop, finish};

/// Parse a string and return a `PhoneNumber`.
#[pyfunction]
#[pyo3(signature = (number, region=None, keep_raw_input=Truth(false), numobj=None, _check_region=Truth(true)))]
#[pyo3(name = "parse")]
#[pyo3(
    text_signature = "(number, region=None, keep_raw_input=False, numobj=None, _check_region=True)"
)]
pub fn parse_number<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
    region: Option<&Bound<'py, PyAny>>,
    keep_raw_input: Truth,
    numobj: Option<&Bound<'py, PyAny>>,
    _check_region: Truth,
) -> PyResult<Bound<'py, PyAny>> {
    let read = || {
        if numobj.is_some() {
            return Err(Stop::Decline);
        }
        let text = characters(number)?;
        let region_name = optional_string(region)?;
        let state = State::current(py)?;
        let found = parse::parse(py, &state, &text, region_name.as_deref(), _check_region.0)?;
        Ok(found.build(py, keep_raw_input.0.then_some(number))?)
    };
    let args = (number, region, keep_raw_input.0, numobj, _check_region.0);
    finish(py, read(), "parse", args)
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
        let region = optional_string(Some(region_dialing_from))?;
        let state = State::current(py)?;
        match parse::parse(py, &state, &text, region.as_deref(), true) {
            Ok(number) => Ok(possible_length(py, &state, &number, Kind::Unknown)?.is_possible()),
            Err(Stop::Refuse(..)) => Ok(false),
            Err(stop) => Err(stop),
        }
    };
    let args = (number, region_dialing_from);
    finish(py, check(), "is_possible_number_string", args)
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
    finish(py, check(), "is_alpha_number", (number,))
}

/// Turn all digits into ASCII digits, and drop everything else unless `keep_non_digits` is set.
#[pyfunction]
#[pyo3(signature = (number, keep_non_digits=Truth(false)))]
#[pyo3(text_signature = "(number, keep_non_digits=False)")]
pub fn normalize_digits_only<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
    keep_non_digits: Truth,
) -> PyResult<Bound<'py, PyAny>> {
    let convert = || -> Step<String> {
        let text = characters(number)?;
        if keep_non_digits.0 {
            return Ok(parse::digits_and_others(&text));
        }
        String::from_utf8(parse::digits_only(&text)).map_err(|_| Stop::Decline)
    };
    let args = (number, keep_non_digits.0);
    finish(py, convert(), "normalize_digits_only", args)
}

/// Drop all characters that cannot be dialled on a mobile phone's keypad.
#[pyfunction]
pub fn normalize_diallable_chars_only<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let result = characters(number).map(|text| parse::diallable(&text));
    finish(py, result, "normalize_diallable_chars_only", (number,))
}

/// Turn letters into the digits of their keys, and keep the formatting.
#[pyfunction]
pub fn convert_alpha_characters_in_number<'py>(
    py: Python<'py>,
    number: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let result = characters(number).map(|text| parse::convert_letters(&text));
    finish(py, result, "convert_alpha_characters_in_number", (number,))
}
