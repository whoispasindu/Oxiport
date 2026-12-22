//! Turns dictionaries into XML.

mod document;
mod options;
mod scalar;
mod text;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyNotImplemented, PyString, PyTuple};

use crate::stop::Stop;
use document::Document;
use options::Options;

/// Writes the document that the original `unparse` writes, or returns `NotImplemented` before it has any effect.
#[pyfunction]
pub fn unparse<'py>(
    input: &Bound<'py, PyAny>,
    encoding: &Bound<'py, PyAny>,
    flags: [Bound<'py, PyAny>; 2],
    comment_key: &Bound<'py, PyAny>,
    options: &Bound<'py, PyDict>,
    types: [Bound<'py, PyTuple>; 2],
    longest: usize,
) -> PyResult<Bound<'py, PyAny>> {
    let py = input.py();
    let written = Options::read(encoding, &flags, comment_key, options, types)
        .and_then(|options| Document::new(options, longest).write(input));
    match written {
        Ok(document) => Ok(PyString::new(py, &document).into_any()),
        Err(Stop::LeaveToPython) => Ok(PyNotImplemented::get(py).to_owned().into_any()),
        Err(Stop::Raised(error)) => Err(error),
    }
}
