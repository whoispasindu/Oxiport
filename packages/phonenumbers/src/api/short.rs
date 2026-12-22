//! Functions for short numbers.

use pyo3::prelude::*;

use super::characters;
use crate::metadata::State;
use crate::number::{Number, string};
use crate::short::ShortNumbers;
use crate::stop::finish;

macro_rules! for_number {
    ($(#[$doc:meta] $name:ident => $method:ident;)*) => {$(
        #[$doc]
        #[pyfunction]
        pub fn $name<'py>(py: Python<'py>, numobj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
            let find = || {
                let state = State::current(py)?;
                ShortNumbers { py, state: &state }.$method(&Number::read(numobj)?)
            };
            finish(py, find(), stringify!($name), (numobj,))
        }
    )*};
}

macro_rules! for_region {
    ($(#[$doc:meta] $name:ident($number:ident) => $method:ident;)*) => {$(
        #[$doc]
        #[pyfunction]
        pub fn $name<'py>(
            py: Python<'py>,
            $number: &Bound<'py, PyAny>,
            region_dialing_from: &Bound<'py, PyAny>,
        ) -> PyResult<Bound<'py, PyAny>> {
            let find = || {
                let state = State::current(py)?;
                let number = Number::read($number)?;
                ShortNumbers { py, state: &state }.$method(&number, &string(region_dialing_from)?)
            };
            finish(py, find(), stringify!($name), ($number, region_dialing_from))
        }
    )*};
}

macro_rules! for_text {
    ($(#[$doc:meta] $name:ident, $start_is_enough:literal;)*) => {$(
        #[$doc]
        #[pyfunction]
        pub fn $name<'py>(
            py: Python<'py>,
            number: &Bound<'py, PyAny>,
            region_code: &Bound<'py, PyAny>,
        ) -> PyResult<Bound<'py, PyAny>> {
            let find = || {
                let state = State::current(py)?;
                let text = characters(number)?;
                let region = string(region_code)?;
                ShortNumbers { py, state: &state }.is_emergency(&text, &region, $start_is_enough)
            };
            finish(py, find(), stringify!($name), (number, region_code))
        }
    )*};
}

for_number! {
    /// Check whether a short number is possible.
    is_possible_short_number => is_possible;
    /// Check whether a short number is valid.
    is_valid_short_number => is_valid;
    /// Get the expected cost of a short number as a `ShortNumberCost`.
    expected_cost => cost;
    /// Check whether a short number belongs to one carrier.
    is_carrier_specific => is_carrier_specific;
}

for_region! {
    /// Check whether a short number is possible when dialled from a region.
    is_possible_short_number_for_region(short_numobj) => is_possible_in;
    /// Check whether a short number is valid in a region.
    is_valid_short_number_for_region(short_numobj) => is_valid_in;
    /// Get the expected cost of a short number in a region as a `ShortNumberCost`.
    expected_cost_for_region(short_numobj) => cost_in;
    /// Check whether a short number belongs to one carrier in a region.
    is_carrier_specific_for_region(numobj) => is_carrier_specific_in;
    /// Check whether a short number is an SMS service in a region.
    is_sms_service_for_region(numobj) => is_sms_service_in;
}

for_text! {
    /// Check whether dialling a number connects to an emergency service.
    connects_to_emergency_number, true;
    /// Check whether a number is exactly that of an emergency service.
    is_emergency_number, false;
}
