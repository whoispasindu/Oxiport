//! The functions that Python calls. Each one takes the arguments of the original.

pub mod names;
pub mod numbers;
pub mod short;
pub mod text;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::chars;
use crate::metadata::Kind;
use crate::number::integer;
use crate::stop::{Step, Stop};

/// Read an argument of which only the truth matters, as in Python's `if`.
fn truth(value: &Bound<'_, PyAny>) -> Step<bool> {
    value.is_truthy().map_err(|_| Stop::Decline)
}

/// Read an argument that has to be exactly a string, as characters.
fn characters(value: &Bound<'_, PyAny>) -> Step<Vec<char>> {
    if !value.is_exact_instance_of::<PyString>() {
        return Err(Stop::Decline);
    }
    let text = value.cast::<PyString>().map_err(|_| Stop::Decline)?;
    let text = text.to_cow().map_err(|_| Stop::Decline)?;
    chars::learn(value.py(), &text)?;
    Ok(text.chars().collect())
}

/// Read a `PhoneNumberType`. Unknown values count as the type "unknown".
fn kind(value: &Bound<'_, PyAny>) -> Step<Kind> {
    Ok(match integer(value)? {
        0 => Kind::FixedLine,
        1 => Kind::Mobile,
        2 => Kind::FixedLineOrMobile,
        3 => Kind::TollFree,
        4 => Kind::PremiumRate,
        5 => Kind::SharedCost,
        6 => Kind::Voip,
        7 => Kind::PersonalNumber,
        8 => Kind::Pager,
        9 => Kind::Uan,
        10 => Kind::Voicemail,
        _ => Kind::Unknown,
    })
}
