//! The functions that Python calls.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyString, PyTuple};

use crate::input::Input;
use crate::layout::Parts;
use crate::nesting::Nesting;
use crate::options::Options;
use crate::original::Original;
use crate::stop::{Outcome, Stop};
use crate::table::draw_table;

/// Draws tables with the settings of the Python module.
#[pyclass(frozen, module = "oxiport_tabulate._core")]
pub struct Library {
    module: Py<PyAny>,
    escape_rules: Py<PyDict>,
    functions: Py<PyDict>,
}

#[pymethods]
impl Library {
    #[new]
    fn new(module: Py<PyAny>, escape_rules: Py<PyDict>, functions: Py<PyDict>) -> Self {
        Self {
            module,
            escape_rules,
            functions,
        }
    }

    /// Draws the table for the arguments of `tabulate`. The result is `None` if `draw_rows` can do it after Python has
    /// read the data, and `False` if only Python can draw it.
    fn draw<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        headers: &Bound<'py, PyAny>,
        show_index: &Bound<'py, PyAny>,
        options: &Bound<'py, PyTuple>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.finish(options, || {
            Input::read(data, headers, show_index).map_err(Stop::before_reading)
        })
    }

    /// Does the same for the results of `_normalize_tabular_data`.
    fn draw_rows<'py>(
        &self,
        rows: &Bound<'py, PyAny>,
        headers: &Bound<'py, PyAny>,
        added_headers: usize,
        options: &Bound<'py, PyTuple>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.finish(options, || {
            Input::read_normalized(rows, headers, added_headers)
        })
    }
}

impl Library {
    fn finish<'py>(
        &self,
        options: &Bound<'py, PyTuple>,
        input: impl FnOnce() -> Outcome<Input<'py>>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = options.py();
        let table = Nesting::enter().and_then(|_nesting| self.table(options, input));
        match table {
            Ok(table) => Ok(Some(table)),
            Err(Stop::NeedsRows) => Ok(None),
            Err(Stop::LeaveToPython) => Ok(Some(PyBool::new(py, false).to_owned().into_any())),
            Err(Stop::Raised(error)) => Err(error),
        }
    }

    fn table<'py>(
        &self,
        options: &Bound<'py, PyTuple>,
        input: impl FnOnce() -> Outcome<Input<'py>>,
    ) -> Outcome<Bound<'py, PyAny>> {
        let py = options.py();
        let options = Options::read(options)?;
        let original = Original::new(self.module.bind(py).clone());
        let parts = Parts {
            functions: self.functions.bind(py),
            escape_rules: self.escape_rules.bind(py),
        };
        let drawn = draw_table(py, &original, &parts, &options, input()?)?;
        let text = PyString::new(py, &drawn.text);
        if !drawn.is_html {
            return Ok(text.into_any());
        }
        Ok(original
            .setting(intern!(py, "JupyterHTMLStr"))?
            .call1((text,))?)
    }
}
