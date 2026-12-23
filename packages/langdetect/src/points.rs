//! Strings as code points, which also holds the lone surrogates that Python allows.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyString, PyStringMethods};

pub const SPACE: u32 = ' ' as u32;

/// The code points of a string.
pub fn read(text: &Bound<'_, PyString>) -> PyResult<Vec<u32>> {
    if let Ok(text) = text.to_cow() {
        return Ok(text.chars().map(u32::from).collect());
    }
    let py = text.py();
    let bytes = text.call_method1(intern!(py, "encode"), ("utf-32-le", "surrogatepass"))?;
    let bytes = bytes.cast::<PyBytes>()?.as_bytes();
    let (chunks, _) = bytes.as_chunks::<4>();
    Ok(chunks
        .iter()
        .map(|chunk| u32::from_le_bytes(*chunk))
        .collect())
}

/// A string of these code points.
pub fn write<'py>(py: Python<'py>, points: &[u32]) -> PyResult<Bound<'py, PyString>> {
    let text: Option<String> = points.iter().map(|&point| char::from_u32(point)).collect();
    if let Some(text) = text {
        return Ok(PyString::new(py, &text));
    }
    let bytes: Vec<u8> = points
        .iter()
        .flat_map(|point| point.to_le_bytes())
        .collect();
    let text = PyBytes::new(py, &bytes)
        .call_method1(intern!(py, "decode"), ("utf-32-le", "surrogatepass"))?;
    Ok(text.cast_into::<PyString>()?)
}
