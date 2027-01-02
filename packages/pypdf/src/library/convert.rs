//! Exact Python-to-Rust type conversions shared by `Library` methods.

use pyo3::prelude::*;
use pyo3::types::PyInt;

use crate::stop::{Found, Stop};

/// Extracts an exact Python `int` (not `bool` or subclass) as `usize`.
pub fn exact_usize(value: &Bound<'_, PyAny>) -> Found<usize> {
    if !value.is_exact_instance_of::<PyInt>() {
        return Err(Stop::NotMine);
    }
    value.extract::<usize>().map_err(|_| Stop::NotMine)
}

/// Extracts an exact `int` or exact `NumberObject` as `usize`.
pub fn int_or_number(value: &Bound<'_, PyAny>, number_cls: &Py<PyAny>) -> Found<usize> {
    if !value.is_exact_instance_of::<PyInt>() && !value.get_type().is(number_cls) {
        return Err(Stop::NotMine);
    }
    value.extract::<usize>().map_err(|_| Stop::NotMine)
}
