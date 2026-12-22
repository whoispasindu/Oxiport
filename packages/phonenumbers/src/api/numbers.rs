//! Functions that take a `PhoneNumber`.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

use super::{characters, kind};
use crate::check;
use crate::compare::{self, Match};
use crate::format::{self, Style};
use crate::metadata::{Kind, State};
use crate::number::{Number, integer, optional_string, string};
use crate::stop::{Step, Stop, finish};

/// Write a phone number in one of the styles of `PhoneNumberFormat`.
#[pyfunction]
pub fn format_number<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
    num_format: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let write = || {
        let style = Style::from_value(integer(num_format)?)?;
        if style == Style::E164 {
            let number = Number::read(numobj)?;
            return if number.national == 0 {
                Err(Stop::Decline)
            } else {
                Ok(number.e164())
            };
        }
        let number = Number::read_with_extension(numobj)?;
        format::format(py, &*State::current(py)?, &number, style)
    };
    finish(py, write(), "format_number", (numobj, num_format))
}

/// Write a phone number for dialling from another region.
#[pyfunction]
pub fn format_out_of_country_calling_number<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
    region_calling_from: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let write = || {
        let number = Number::read_with_extension(numobj)?;
        let from = string(region_calling_from)?;
        format::format_from_abroad(py, &*State::current(py)?, &number, &from)
    };
    let args = (numobj, region_calling_from);
    finish(py, write(), "format_out_of_country_calling_number", args)
}

/// Get the national number with its leading zeros.
#[pyfunction]
pub fn national_significant_number<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let digits =
        Number::read(numobj).map(|number| number.national_significant().as_str().to_owned());
    finish(py, digits, "national_significant_number", (numobj,))
}

/// Get the type of a valid phone number.
#[pyfunction]
pub fn number_type<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let find = || {
        let number = Number::read(numobj)?;
        Ok(check::kind_of(py, &*State::current(py)?, &number)? as i32)
    };
    finish(py, find(), "number_type", (numobj,))
}

/// Get the region where a phone number is from.
#[pyfunction]
pub fn region_code_for_number<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let find = || {
        let number = Number::read(numobj)?;
        let state = State::current(py)?;
        Ok(check::region_of(py, &state, &number)?.map(str::to_owned))
    };
    finish(py, find(), "region_code_for_number", (numobj,))
}

/// Check whether a phone number matches a valid pattern.
#[pyfunction]
pub fn is_valid_number<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let check = || {
        let number = Number::read(numobj)?;
        check::is_valid(py, &*State::current(py)?, &number)
    };
    finish(py, check(), "is_valid_number", (numobj,))
}

/// Check whether a phone number is valid for a region.
#[pyfunction]
pub fn is_valid_number_for_region<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
    region_code: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let check = || {
        let number = Number::read(numobj)?;
        match optional_string(Some(region_code))? {
            Some(region) => check::is_valid_in(py, &*State::current(py)?, &number, &region),
            None => Ok(false),
        }
    };
    let args = (numobj, region_code);
    finish(py, check(), "is_valid_number_for_region", args)
}

fn length(
    py: Python<'_>,
    numobj: &Bound<'_, PyAny>,
    numtype: Option<&Bound<'_, PyAny>>,
) -> Step<check::Length> {
    let kind = numtype.map_or(Ok(Kind::Unknown), kind)?;
    let number = Number::read(numobj)?;
    check::possible_length(py, &*State::current(py)?, &number, kind)
}

/// Check whether a number is possible, going by its length.
#[pyfunction]
pub fn is_possible_number<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let result = length(py, numobj, None).map(check::Length::is_possible);
    finish(py, result, "is_possible_number", (numobj,))
}

/// Check whether a number is possible for a type.
#[pyfunction]
pub fn is_possible_number_for_type<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
    numtype: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let result = length(py, numobj, Some(numtype)).map(check::Length::is_possible);
    let args = (numobj, numtype);
    finish(py, result, "is_possible_number_for_type", args)
}

/// Check whether a number is possible, with the reason as a `ValidationResult`.
#[pyfunction]
pub fn is_possible_number_with_reason<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let result = length(py, numobj, None).map(|length| length as i32);
    finish(py, result, "is_possible_number_with_reason", (numobj,))
}

/// Check whether a number is possible for a type, with the reason as a `ValidationResult`.
#[pyfunction]
pub fn is_possible_number_for_type_with_reason<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
    numtype: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let result = length(py, numobj, Some(numtype)).map(|length| length as i32);
    let args = (numobj, numtype);
    finish(py, result, "is_possible_number_for_type_with_reason", args)
}

/// Check whether a phone number belongs to a place.
#[pyfunction]
pub fn is_number_geographical<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let check = || {
        let number = Number::read(numobj)?;
        let kind = check::kind_of(py, &*State::current(py)?, &number)?;
        Ok(check::is_geographical(kind, number.country))
    };
    finish(py, check(), "is_number_geographical", (numobj,))
}

/// Check whether a number can be dialled from other countries.
#[pyfunction]
pub fn can_be_internationally_dialled<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let check = || {
        let number = Number::read(numobj)?;
        check::is_reachable(py, &*State::current(py)?, &number)
    };
    finish(py, check(), "can_be_internationally_dialled", (numobj,))
}

/// Compare two phone numbers, given as `PhoneNumber` objects or as strings.
#[pyfunction]
pub fn is_number_match<'py>(
    py: Python<'py>,
    num1: &Bound<'py, PyAny>,
    num2: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    static CLASS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let class = CLASS.import(py, "oxiport_phonenumbers.phonenumber", "PhoneNumber")?;
    let compare = || -> Step<Match> {
        let state = State::current(py)?;
        let read = Number::read_with_extension;
        match (num1.is_instance(class)?, num2.is_instance(class)?) {
            (true, true) => Ok(compare::numbers(&read(num1)?, &read(num2)?)),
            (true, false) => compare::number_and_text(py, &state, &read(num1)?, &characters(num2)?),
            (false, true) => compare::number_and_text(py, &state, &read(num2)?, &characters(num1)?),
            (false, false) => compare::texts(py, &state, &characters(num1)?, &characters(num2)?),
        }
    };
    let result = compare().map(|found| found as i32);
    finish(py, result, "is_number_match", (num1, num2))
}
