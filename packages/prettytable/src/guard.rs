//! Notices when a program has changed something that the Rust code repeats.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::stop::{Found, Stop};

/// The names of a module or a class, and what they stood for when the library was loaded.
#[derive(Debug)]
struct Names {
    live: Py<PyAny>,
    saved: Py<PyAny>,
    /// How many names there are. A new one can hide a function of Python itself.
    count: AtomicUsize,
    /// The names that matter, with their values.
    wanted: Vec<(Py<PyString>, Py<PyAny>)>,
}

impl Names {
    fn new(live: &Bound<'_, PyAny>, wanted: &[&str]) -> PyResult<Self> {
        let py = live.py();
        let wanted = wanted
            .iter()
            .map(|name| {
                let name = PyString::intern(py, name);
                Ok((name.clone().unbind(), live.get_item(name)?.unbind()))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            live: live.clone().unbind(),
            saved: live.call_method0("copy")?.unbind(),
            count: AtomicUsize::new(live.len()?),
            wanted,
        })
    }

    fn is_unchanged(&self, py: Python<'_>) -> PyResult<bool> {
        let live = self.live.bind(py);
        for (name, value) in &self.wanted {
            if !live.get_item(name)?.is(value) {
                return Ok(false);
            }
        }
        Ok(live.len()? == self.count.load(Ordering::Relaxed))
    }

    fn check(&self, is_same: &Bound<'_, PyAny>) -> Found<()> {
        let py = is_same.py();
        if matches!(self.is_unchanged(py), Ok(true)) {
            return Ok(());
        }
        if !is_same.call1((&self.live, &self.saved))?.is_truthy()? {
            return Err(Stop::NotMine);
        }
        self.count
            .store(self.live.bind(py).len()?, Ordering::Relaxed);
        Ok(())
    }

    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.live)?;
        visit.call(&self.saved)?;
        for (_, value) in &self.wanted {
            visit.call(value)?;
        }
        Ok(())
    }
}

fn dict_of<'py>(module: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    module.get_item(name)?.getattr("__dict__")
}

fn table_names(module: &Bound<'_, PyAny>) -> PyResult<Names> {
    Names::new(
        &dict_of(module, "PrettyTable")?,
        &[
            "__getattr__",
            "add_row",
            "field_names",
            "_format_rows",
            "_format_row",
            "_format_value",
            "_compute_widths",
            "_compute_table_width",
            "_get_padding_widths",
            "_stringify_hrule",
            "_stringify_title",
            "_stringify_header",
            "_stringify_row",
            "_justify",
            "none_format",
            "max_width",
            "min_width",
            "min_table_width",
            "vertical_char",
            "left_junction_char",
            "right_junction_char",
            "junction_char",
        ],
    )
}

fn rule_names(module: &Bound<'_, PyAny>) -> PyResult<[Names; 2]> {
    Ok([
        Names::new(
            &dict_of(module, "HRuleStyle")?,
            &["FRAME", "ALL", "NONE", "HEADER"],
        )?,
        Names::new(&dict_of(module, "VRuleStyle")?, &["FRAME", "ALL", "NONE"])?,
    ])
}

fn text_names(module: &Bound<'_, PyAny>, wcwidth: &Bound<'_, PyAny>) -> PyResult<[Names; 2]> {
    Ok([
        Names::new(&dict_of(module, "TableStyle")?, &["MARKDOWN"])?,
        Names::new(
            &wcwidth.getattr("__dict__")?,
            &["width", "ljust", "rjust", "center", "wrap"],
        )?,
    ])
}

/// Definitions used by the Rust paths.
#[derive(Debug)]
pub struct Guard {
    globals: Names,
    table: Names,
    insertion: [Names; 2],
    observable: Names,
    rules: [Names; 2],
    text: [Names; 2],
    is_same: Py<PyAny>,
}

impl Guard {
    /// Captures definitions used by the Rust paths.
    pub fn new(
        module: &Bound<'_, PyAny>,
        wcwidth: &Bound<'_, PyAny>,
        is_same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            globals: Names::new(
                module,
                &[
                    "PrettyTable",
                    "ObservableDict",
                    "HRuleStyle",
                    "VRuleStyle",
                    "TableStyle",
                    "BASE_ALIGN_VALUE",
                    "_get_size",
                    "_str_block_width",
                ],
            )?,
            table: table_names(module)?,
            insertion: [
                Names::new(module, &["PrettyTable"])?,
                Names::new(
                    &dict_of(module, "PrettyTable")?,
                    &["__getattr__", "add_row", "field_names"],
                )?,
            ],
            observable: Names::new(
                &dict_of(module, "ObservableDict")?,
                &["__init__", "__setitem__", "__deepcopy__"],
            )?,
            rules: rule_names(module)?,
            text: text_names(module, wcwidth)?,
            is_same: is_same.clone().unbind(),
        })
    }

    /// Checks definitions used for batch insertion.
    pub fn check_insert(&self, py: Python<'_>) -> Found<()> {
        let same = self.is_same.bind(py);
        self.insertion
            .iter()
            .try_for_each(|names| names.check(same))
    }

    /// Checks definitions used for row formatting.
    pub fn check(&self, py: Python<'_>) -> Found<()> {
        let same = self.is_same.bind(py);
        self.globals.check(same)?;
        self.table.check(same)?;
        self.observable.check(same)
    }

    /// Checks definitions used for formatting and drawing rules.
    pub fn check_rules(&self, py: Python<'_>) -> Found<()> {
        self.check(py)?;
        let same = self.is_same.bind(py);
        self.rules.iter().try_for_each(|names| names.check(same))
    }

    /// Checks definitions used to render a plain-text table.
    pub fn check_text(&self, py: Python<'_>) -> Found<()> {
        self.check_rules(py)?;
        let same = self.is_same.bind(py);
        self.text.iter().try_for_each(|names| names.check(same))
    }

    /// Visits all stored Python references for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for names in [&self.globals, &self.table, &self.observable]
            .into_iter()
            .chain(&self.rules)
            .chain(&self.insertion)
            .chain(&self.text)
        {
            names.traverse(visit)?;
        }
        visit.call(&self.is_same)
    }
}
