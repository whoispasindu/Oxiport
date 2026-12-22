//! Single values as text.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyFloat, PyInt, PyString};

use crate::stop::{Outcome, Stop};
use crate::write::options::Options;

/// The text of a value, if it can be had without running code of the program.
pub fn text<'a>(value: &'a Bound<'_, PyAny>, options: &Options<'_>) -> Outcome<Cow<'a, str>> {
    if let Ok(text) = value.cast_exact::<PyString>() {
        return exact(text);
    }
    if let Ok(flag) = value.cast_exact::<PyBool>() {
        return Ok(Cow::Borrowed(if flag.is_true() { "true" } else { "false" }));
    }
    if let Ok(bytes) = value.cast_exact::<PyBytes>() {
        return match std::str::from_utf8(bytes.as_bytes()) {
            Ok(text) if options.is_utf8 => Ok(Cow::Borrowed(text)),
            _ => Err(Stop::LeaveToPython),
        };
    }
    if value.is_exact_instance_of::<PyInt>()
        || value.is_exact_instance_of::<PyFloat>()
        || value.is_none()
        || options.is_plain(value)
    {
        let text = value.str().map_err(|_| Stop::LeaveToPython)?;
        return Ok(Cow::Owned(exact(&text)?.into_owned()));
    }
    Err(Stop::LeaveToPython)
}

/// The text of a string. Lone surrogates are left to Python.
pub fn exact<'a>(text: &'a Bound<'_, PyString>) -> Outcome<Cow<'a, str>> {
    text.to_cow().map_err(|_| Stop::LeaveToPython)
}
