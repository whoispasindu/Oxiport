//! Exact built-in types and frozen event slots.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyInt, PyList, PyString, PyTuple};

use crate::grammar;
use crate::stop::{Found, Stop, Watch};

pub fn require(condition: bool) -> Found<()> {
    condition.then_some(()).ok_or(Stop::NotMine)
}

pub fn bytes<'py>(value: &Bound<'py, PyAny>) -> Found<Bound<'py, PyBytes>> {
    value
        .cast_exact::<PyBytes>()
        .cloned()
        .map_err(|_| Stop::NotMine)
}

pub fn field<'py>(value: &Bound<'py, PyAny>, parsed: bool) -> Found<Bound<'py, PyBytes>> {
    if let Ok(data) = value.cast_exact::<PyBytes>() {
        return Ok(data.clone());
    }
    require(!parsed)?;
    let string = value.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let text = string.to_cow().map_err(|_| Stop::NotMine)?;
    require(text.is_ascii())?;
    Ok(PyBytes::new(value.py(), text.as_bytes()))
}

/// Check long immutable byte strings outside the interpreter lock.
fn scan(py: Python<'_>, input: &[u8], valid: fn(&[u8]) -> bool) -> Found<()> {
    if input.len() <= 65536 {
        return require(valid(input));
    }
    py.detach(|| {
        let mut watch = Watch::default();
        for part in input.chunks(1024) {
            watch.step()?;
            require(valid(part))?;
        }
        Ok(())
    })
}

pub fn request_line(py: Python<'_>, method: &[u8], target: &[u8]) -> Found<()> {
    scan(py, method, grammar::token)?;
    scan(py, target, grammar::target)
}

pub fn header_line(py: Python<'_>, key: &[u8], data: &[u8]) -> Found<()> {
    scan(py, key, grammar::token)?;
    require(grammar::edges(data))?;
    scan(py, data, grammar::text)
}

pub fn number(value: &Bound<'_, PyAny>) -> Found<usize> {
    value.cast_exact::<PyInt>().map_err(|_| Stop::NotMine)?;
    value.extract().map_err(|_| Stop::NotMine)
}

pub fn boolean(value: &Bound<'_, PyAny>) -> Found<bool> {
    Ok(value
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true())
}

pub fn sequence(value: &Bound<'_, PyAny>) -> Found<usize> {
    if let Ok(list) = value.cast_exact::<PyList>() {
        return Ok(list.len());
    }
    value
        .cast_exact::<PyTuple>()
        .map(|t| t.len())
        .map_err(|_| Stop::NotMine)
}

pub fn instance(value: &Bound<'_, PyAny>, class: &Py<PyAny>, size: usize) -> Found<()> {
    require(value.get_type().is(class))?;
    let dict = value.getattr(pyo3::intern!(value.py(), "__dict__"))?;
    let attrs = dict.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
    require(attrs.len() == size)
}

macro_rules! attr {
    ($obj:expr, $name:literal) => {
        ($obj)
            .getattr(pyo3::intern!(($obj).py(), $name))
            .map_err(|_| $crate::stop::Stop::NotMine)?
    };
}

macro_rules! slots {
    ($names:expr, $obj:expr, $($key:literal => $value:expr),+ $(,)?) => {{
        let py = ($obj).py();
        let setter = $names.set.bind(py);
        $(setter.call1(($obj, pyo3::intern!(py, $key), $value))?;)+
    }};
}

pub(crate) use {attr, slots};
