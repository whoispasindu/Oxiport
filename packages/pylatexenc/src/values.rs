//! Exact Python types and plain instance dictionaries.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyString};

use crate::stop::{Found, Stop};

pub fn text<'a>(obj: &'a Bound<'_, PyAny>) -> Found<Cow<'a, str>> {
    obj.cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?
        .to_cow()
        .map_err(|_| Stop::NotMine)
}

pub fn flag(obj: &Bound<'_, PyAny>) -> Found<bool> {
    Ok(obj
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true())
}

pub fn dict<'py>(obj: &Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
    obj.cast_exact::<PyDict>()
        .cloned()
        .map_err(|_| Stop::NotMine)
}

pub fn attrs<'py>(obj: &Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
    dict(&obj.getattr(pyo3::intern!(obj.py(), "__dict__"))?)
}

pub fn named(obj: &Bound<'_, PyAny>, names: &[&str]) -> Found<()> {
    let own = attrs(obj)?;
    if own.len() != names.len() {
        return Err(Stop::NotMine);
    }
    for key in own.keys() {
        if !names.contains(&text(&key)?.as_ref()) {
            return Err(Stop::NotMine);
        }
    }
    Ok(())
}

pub fn get<'py>(dict: &Bound<'py, PyDict>, key: &Bound<'py, PyString>) -> Found<Bound<'py, PyAny>> {
    dict.get_item(key)?.ok_or(Stop::NotMine)
}
