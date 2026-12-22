//! Calls to the original Python code for unusual values.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedStr;
use pyo3::types::{PyBool, PyBytes, PyFloat, PyInt, PyList, PyString};

use crate::cell::Cell;
use crate::stop::{Outcome, Stop};
use crate::value::Kind;

/// The original library.
pub struct Original<'py> {
    module: Bound<'py, PyAny>,
}

impl<'py> Original<'py> {
    /// Uses the library in this module.
    pub fn new(module: Bound<'py, PyAny>) -> Self {
        Self { module }
    }

    /// Reads a setting.
    pub fn setting(&self, name: &Bound<'py, PyString>) -> PyResult<Bound<'py, PyAny>> {
        self.module.getattr(name)
    }

    /// The function that measures wide characters, if `wcwidth` is installed.
    pub fn wide_measure(&self) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = self.module.py();
        let wcwidth = self.module.getattr(intern!(py, "wcwidth"))?;
        if wcwidth.is_none() {
            Ok(None)
        } else {
            wcwidth.getattr(intern!(py, "wcswidth")).map(Some)
        }
    }

    /// Calls `_to_str`.
    pub fn text(&self, value: &Bound<'py, PyAny>) -> Outcome<PyBackedStr> {
        let py = self.module.py();
        let text = self.module.call_method1(intern!(py, "_to_str"), (value,))?;
        read_text(&text)
    }

    /// Calls `_type`.
    pub fn kind(&self, cell: &Cell<'py>, parses_numbers: bool) -> Outcome<Kind> {
        let py = self.module.py();
        let arguments = (cell.to_python(py)?, true, parses_numbers);
        let found = self.module.call_method1(intern!(py, "_type"), arguments)?;
        let known = [
            (py.get_type::<PyBool>(), Kind::Bool),
            (py.get_type::<PyInt>(), Kind::Int),
            (py.get_type::<PyFloat>(), Kind::Float),
            (py.get_type::<PyBytes>(), Kind::Bytes),
            (py.get_type::<PyString>(), Kind::Text),
        ];
        Ok(known
            .iter()
            .find(|(kind, _)| found.is(kind))
            .map_or(Kind::Missing, |(_, kind)| *kind))
    }

    /// Calls `_format`.
    pub fn format(
        &self,
        cell: &Cell<'py>,
        kind: Kind,
        formats: (&str, &str),
        missing: &str,
        has_codes: bool,
    ) -> Outcome<String> {
        let py = self.module.py();
        let kind = match kind {
            Kind::Missing => py.None().bind(py).get_type(),
            Kind::Bool => py.get_type::<PyBool>(),
            Kind::Int => py.get_type::<PyInt>(),
            Kind::Float => py.get_type::<PyFloat>(),
            Kind::Bytes => py.get_type::<PyBytes>(),
            Kind::Text => py.get_type::<PyString>(),
        };
        let arguments = (
            cell.to_python(py)?,
            kind,
            formats.0,
            formats.1,
            missing,
            has_codes,
        );
        let text = self
            .module
            .call_method1(intern!(py, "_format"), arguments)?;
        read_text(&text)
    }

    /// Calls `_afterpoint`.
    pub fn decimals(&self, text: &str) -> Outcome<i64> {
        let py = self.module.py();
        Ok(self
            .module
            .call_method1(intern!(py, "_afterpoint"), (text,))?
            .extract()?)
    }

    /// Calls `_wrap_text_to_colwidths` with a single cell.
    pub fn wrap(
        &self,
        cell: &Cell<'py>,
        width: usize,
        parses_number: bool,
        missing: &Bound<'py, PyAny>,
        breaks: (bool, bool),
    ) -> Outcome<Cell<'py>> {
        let py = self.module.py();
        let rows = PyList::new(py, [PyList::new(py, [cell.to_python(py)?])?])?;
        let numbers = PyList::new(py, [parses_number])?;
        let arguments = (
            rows,
            PyList::new(py, [width])?,
            numbers,
            missing,
            breaks.0,
            breaks.1,
        );
        let wrapped = self
            .module
            .call_method1(intern!(py, "_wrap_text_to_colwidths"), arguments)?;
        Cell::read(wrapped.get_item(0)?.get_item(0)?)
    }
}

/// Reads a text. Those of other classes can have methods of their own.
fn read_text<'py, T: FromPyObjectOwned<'py>>(text: &Bound<'py, PyAny>) -> Outcome<T> {
    if !text.is_exact_instance_of::<PyString>() {
        return Err(Stop::LeaveToPython);
    }
    text.extract().map_err(|_| Stop::LeaveToPython)
}
