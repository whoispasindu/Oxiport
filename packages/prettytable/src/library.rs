//! Connects the Python hooks to the Rust renderers.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyString, PyTuple};

use crate::guard::Guard;
use crate::ruler::Ruler;
use crate::stop::{Found, Stop, Watch, finish};
use crate::types::Classes;
use crate::{csv_body, format, html_body, markup, options, render, rows, text_options, width};

#[derive(Debug)]
struct State {
    guard: Guard,
    classes: Classes,
    escape: Py<PyAny>,
    writer: Py<PyAny>,
    buffer: Py<PyAny>,
}

impl State {
    fn text(
        &self,
        table: &Bound<'_, PyAny>,
        opts: &Bound<'_, PyAny>,
        rows: &Bound<'_, PyAny>,
        dividers: &Bound<'_, PyAny>,
    ) -> Found<String> {
        let py = table.py();
        self.guard.check_text(py)?;
        let dict = options::open_table(table, &self.classes)?;
        let opts = option_dict(opts)?;
        let dividers = read_dividers(dividers)?;
        let spec = format::read_format_spec(&dict, &self.classes)?;
        let cfg =
            text_options::read_text_config(&dict, opts, spec.field_names.clone(), &self.classes)?;
        let grid = format::format_rows(format::list(rows)?, &spec)?;
        let mut ruler = Ruler::new(py, &self.classes);
        let widths = width::compute_widths(&grid, &cfg, &mut ruler)?;
        let rendered = render::render_table(py, &grid, &dividers, &cfg, &widths, &mut ruler)?;
        let py_widths = PyList::new(py, &widths)?;
        let py_hrule = PyString::new(py, &rendered.hrule);
        dict.set_item(pyo3::intern!(py, "_widths"), py_widths)?;
        dict.set_item(pyo3::intern!(py, "_hrule"), py_hrule)?;
        Ok(rendered.output)
    }

    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.guard.traverse(visit)?;
        self.classes.traverse(visit)?;
        visit.call(&self.escape)?;
        visit.call(&self.writer)?;
        visit.call(&self.buffer)
    }
}

fn option_dict<'a, 'py>(opts: &'a Bound<'py, PyAny>) -> Found<&'a Bound<'py, PyDict>> {
    opts.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)
}

fn read_dividers(dividers: &Bound<'_, PyAny>) -> Found<Vec<bool>> {
    let list = format::list(dividers)?;
    let mut out = Vec::with_capacity(list.len());
    let mut watch = Watch::default();
    for item in list.iter() {
        watch.step()?;
        let flag = item.cast_exact::<PyBool>().map_err(|_| Stop::NotMine)?;
        out.push(flag.is_true());
    }
    Ok(out)
}

/// Owns the definitions and exposes the renderers to Python.
#[pyclass(module = "oxiport_prettytable._core")]
#[derive(Debug)]
pub struct Library {
    state: Option<State>,
}

impl Library {
    fn state(&self) -> Found<&State> {
        self.state.as_ref().ok_or(Stop::NotMine)
    }
}

#[pymethods]
impl Library {
    #[new]
    fn new(
        module: &Bound<'_, PyAny>,
        externals: &Bound<'_, PyTuple>,
        is_same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let wcwidth = externals.get_item(0)?;
        let classes = Classes::new(module, &wcwidth)?;
        wcwidth.getattr("width")?;
        Ok(Self {
            state: Some(State {
                guard: Guard::new(module, &wcwidth, is_same)?,
                classes,
                escape: externals.get_item(1)?.unbind(),
                writer: externals.get_item(2)?.unbind(),
                buffer: externals.get_item(3)?.unbind(),
            }),
        })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(state) = &self.state {
            state.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.state = None;
    }

    /// Renders a text table and stores its widths and middle rule.
    fn text_table(
        &self,
        table: &Bound<'_, PyAny>,
        opts: &Bound<'_, PyAny>,
        rows: &Bound<'_, PyAny>,
        dividers: &Bound<'_, PyAny>,
    ) -> PyResult<Option<String>> {
        finish(
            self.state()
                .and_then(|s| s.text(table, opts, rows, dividers)),
        )
    }

    /// Formats and renders an HTML body using the original escaping rules.
    fn html_body(
        &self,
        table: &Bound<'_, PyAny>,
        opts: &Bound<'_, PyAny>,
        rows: &Bound<'_, PyAny>,
        linebreak: &str,
        escape: &Bound<'_, PyAny>,
        padding: &Bound<'_, PyAny>,
    ) -> PyResult<Option<String>> {
        finish((|| {
            let state = self.state()?;
            if !escape.is(&state.escape) {
                return Err(Stop::NotMine);
            }
            state.guard.check(table.py())?;
            html_body::render(
                table,
                option_dict(opts)?,
                rows,
                linebreak,
                padding,
                &state.classes,
            )
        })())
    }

    /// Formats and renders the rows written by the default CSV writer.
    fn csv_body(
        &self,
        table: &Bound<'_, PyAny>,
        opts: &Bound<'_, PyAny>,
        rows: &Bound<'_, PyAny>,
        delimiter: &Bound<'_, PyAny>,
        functions: &Bound<'_, PyTuple>,
    ) -> PyResult<Option<String>> {
        finish((|| {
            let state = self.state()?;
            if !functions.get_item(0)?.is(&state.writer)
                || !functions.get_item(1)?.is(&state.buffer)
            {
                return Err(Stop::NotMine);
            }
            state.guard.check(table.py())?;
            csv_body::render(table, option_dict(opts)?, rows, delimiter, &state.classes)
        })())
    }

    /// Formats and renders LaTeX data rows and the closing markup.
    fn latex_body(
        &self,
        table: &Bound<'_, PyAny>,
        opts: &Bound<'_, PyAny>,
        rows: &Bound<'_, PyAny>,
        fields: &Bound<'_, PyAny>,
        formatted: bool,
    ) -> PyResult<Option<String>> {
        finish((|| {
            let state = self.state()?;
            state.guard.check_rules(table.py())?;
            markup::latex(
                table,
                option_dict(opts)?,
                rows,
                fields,
                formatted,
                &state.classes,
            )
        })())
    }

    /// Formats and renders MediaWiki data rows and the closing markup.
    fn mediawiki_body(
        &self,
        table: &Bound<'_, PyAny>,
        fields: &Bound<'_, PyAny>,
        rows: &Bound<'_, PyAny>,
    ) -> PyResult<Option<String>> {
        finish((|| {
            let state = self.state()?;
            state.guard.check(table.py())?;
            markup::mediawiki(table, fields, rows, &state.classes)
        })())
    }

    /// Appends plain rows in a batch.
    fn add_rows(
        &self,
        table: &Bound<'_, PyAny>,
        rows: &Bound<'_, PyAny>,
        divider: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        finish((|| {
            let state = self.state()?;
            state.guard.check_insert(table.py())?;
            rows::add_rows(table, rows, divider, &state.classes)
        })())
    }
}
