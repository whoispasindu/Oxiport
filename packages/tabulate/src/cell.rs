//! The values in a table.

use std::fmt::Write;
use std::ops::Deref;

use pyo3::prelude::*;
use pyo3::pybacked::PyBackedStr;
use pyo3::types::{PyBool, PyFloat, PyInt, PyString};

use crate::float::FloatFormat;
use crate::stop::{Outcome, Stop};
use crate::text::strip;

const SEPARATOR: &str = "\x01";

/// A text from Python or one made here.
pub enum Text {
    /// Shares its memory with a Python string.
    Python(PyBackedStr),
    /// Made here.
    Owned(String),
}

impl Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        match self {
            Self::Python(text) => text,
            Self::Owned(text) => text,
        }
    }
}

impl Text {
    /// Reads a `str`, unless it is of a subclass or has lone surrogates.
    pub fn read(value: &Bound<'_, PyAny>) -> Outcome<Self> {
        let text = value
            .cast_exact::<PyString>()
            .map_err(|_| Stop::LeaveToPython)?;
        PyBackedStr::try_from(text.clone())
            .map(Self::Python)
            .map_err(|_| Stop::LeaveToPython)
    }

    /// Whether it asks for a line instead of a row.
    pub fn is_separator(&self) -> bool {
        self.contains(SEPARATOR) && strip(self) == SEPARATOR
    }
}

/// One value.
pub enum Cell<'py> {
    /// `None`
    Missing,
    /// A `bool`.
    Bool(bool),
    /// An `int` of a usual size.
    Int(i64),
    /// A `float`.
    Float(f64),
    /// A `str`.
    Text(Text),
    /// Anything else, which the original code turns into text.
    Other(Bound<'py, PyAny>),
}

impl<'py> Cell<'py> {
    /// Reads a Python object.
    pub fn read(value: Bound<'py, PyAny>) -> Outcome<Self> {
        if value.is_exact_instance_of::<PyString>() {
            return Text::read(&value).map(Self::Text);
        }
        if value.is_none() {
            return Ok(Self::Missing);
        }
        if let Ok(number) = value.cast_exact::<PyFloat>() {
            return Ok(Self::Float(number.value()));
        }
        if value.is_exact_instance_of::<PyInt>()
            && let Ok(number) = value.extract()
        {
            return Ok(Self::Int(number));
        }
        if let Ok(flag) = value.cast_exact::<PyBool>() {
            return Ok(Self::Bool(flag.is_true()));
        }
        Ok(Self::Other(value))
    }

    /// Gives the value back to Python.
    pub fn to_python(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(match self {
            Self::Missing => py.None().into_bound(py),
            Self::Bool(flag) => PyBool::new(py, *flag).to_owned().into_any(),
            Self::Int(number) => number.into_pyobject(py)?.into_any(),
            Self::Float(number) => PyFloat::new(py, *number).into_any(),
            Self::Text(Text::Python(text)) => text.into_pyobject(py)?.into_any(),
            Self::Text(Text::Owned(text)) => PyString::new(py, text).into_any(),
            Self::Other(value) => value.clone(),
        })
    }

    /// Appends what `str` returns for the usual types, and tells whether it is one.
    pub fn write(&self, out: &mut String) -> bool {
        match self {
            Self::Missing => out.push_str("None"),
            Self::Bool(flag) => out.push_str(if *flag { "True" } else { "False" }),
            Self::Int(number) => {
                let _ = write!(out, "{number}");
            }
            Self::Float(number) => FloatFormat::Shortest.write(*number, out),
            Self::Text(text) => out.push_str(text),
            Self::Other(_) => return false,
        }
        true
    }

    /// Does what `str` does with the usual types.
    pub fn text(&self) -> Option<String> {
        let mut out = String::new();
        self.write(&mut out).then_some(out)
    }

    /// Whether it asks for a line instead of a row.
    pub fn is_separator(&self) -> bool {
        matches!(self, Self::Text(text) if text.is_separator())
    }
}
