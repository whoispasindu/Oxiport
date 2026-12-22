//! Functions of the geocoder, carrier and timezone modules.

use pyo3::prelude::*;

use crate::check::{kind_of, region_of};
use crate::metadata::{Kind, State};
use crate::names::{self, Language};
use crate::number::Number;
use crate::stop::{Step, finish};

type Args<'a, 'py> = (
    &'a Bound<'py, PyAny>,
    &'a Bound<'py, PyAny>,
    Option<&'a Bound<'py, PyAny>>,
    Option<&'a Bound<'py, PyAny>>,
);

macro_rules! in_language {
    ($(#[$doc:meta] $name:ident => $function:path;)*) => {$(
        #[$doc]
        #[pyfunction]
        #[pyo3(signature = (numobj, lang, script=None, region=None))]
        pub fn $name<'py>(
            py: Python<'py>,
            numobj: &Bound<'py, PyAny>,
            lang: &Bound<'py, PyAny>,
            script: Option<&Bound<'py, PyAny>>,
            region: Option<&Bound<'py, PyAny>>,
        ) -> PyResult<Bound<'py, PyAny>> {
            let args: Args<'_, 'py> = (numobj, lang, script, region);
            let find = || {
                let language = Language::read(lang, script, region)?;
                let number = Number::read(numobj)?;
                $function(py, &*State::current(py)?, &number, &language)
            };
            finish(py, find(), stringify!($name), args)
        }
    )*};
}

in_language! {
    /// Get the name of the country of a phone number.
    country_name_for_number => country_name;
    /// Describe where a phone number that is known to be valid is from.
    description_for_valid_number => names::description_of_valid;
    /// Describe where a phone number is from.
    description_for_number => names::description;
    /// Get the carrier of a phone number that is known to be a valid mobile number.
    name_for_valid_number => valid_carrier;
    /// Get the carrier of a phone number, which is empty if it is no mobile number.
    name_for_number => carrier;
    /// Get the carrier of a phone number only where numbers cannot move to another carrier.
    safe_display_name => safe_carrier;
}

type Text<'py> = Step<Bound<'py, PyAny>>;

fn country_name<'py>(
    py: Python<'py>,
    state: &State,
    number: &Number,
    language: &Language,
) -> Text<'py> {
    names::country_name(py, state, number, &language.code)
}

fn valid_carrier<'py>(
    py: Python<'py>,
    _: &State,
    number: &Number,
    language: &Language,
) -> Text<'py> {
    names::carrier_name(py, number, language)
}

fn carrier<'py>(py: Python<'py>, state: &State, number: &Number, language: &Language) -> Text<'py> {
    match kind_of(py, state, number)? {
        Kind::Mobile | Kind::FixedLineOrMobile | Kind::Pager => {
            names::carrier_name(py, number, language)
        }
        _ => Ok("".into_pyobject(py).map_err(PyErr::from)?.into_any()),
    }
}

fn safe_carrier<'py>(
    py: Python<'py>,
    state: &State,
    number: &Number,
    language: &Language,
) -> Text<'py> {
    let metadata = match region_of(py, state, number)? {
        Some(region) => state.region(py, region)?,
        None => None,
    };
    if metadata.is_some_and(|metadata| metadata.mobile_number_portable) {
        return Ok("".into_pyobject(py).map_err(PyErr::from)?.into_any());
    }
    carrier(py, state, number, language)
}

/// Get the time zones of a phone number that is known to belong to a place.
#[pyfunction]
pub fn time_zones_for_geographical_number<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let find = || names::time_zones_of_geographical(py, &Number::read(numobj)?);
    finish(py, find(), "time_zones_for_geographical_number", (numobj,))
}

/// Get the time zones of a phone number.
#[pyfunction]
pub fn time_zones_for_number<'py>(
    py: Python<'py>,
    numobj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let find = || {
        let number = Number::read(numobj)?;
        names::time_zones(py, &*State::current(py)?, &number)
    };
    finish(py, find(), "time_zones_for_number", (numobj,))
}
