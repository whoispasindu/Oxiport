//! Entry points called by `oxiport_striprtf.striprtf`.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::guard::Guard;
use crate::output::finish_phase2;
use crate::pictures;
use crate::state;
use crate::stop::{Found, Stop, Watch, finish};
use crate::tables::Tables;

/// Byte length above which pure-Rust work detaches from the Python interpreter.
const DETACH_THRESHOLD: usize = 32_768;

/// Names in `oxiport_striprtf.striprtf` whose bindings must stay unchanged.
const WATCHED: &[&str] = &[
    "PATTERN",
    "HYPERLINKS",
    "FONTTABLE",
    "FONTTABLE_START",
    "BRACE",
    "destinations",
    "specialchars",
    "sectionchars",
    "charset_map",
    "remove_pict_groups",
    "font_table_group",
    "codecs",
    "re",
];

#[derive(Debug)]
struct Core {
    guard: Guard,
    tables: Tables,
}

/// The fast paths and their original Python bindings.
#[pyclass(module = "oxiport_striprtf._core")]
#[derive(Debug)]
pub struct Library(Option<Core>);

#[pymethods]
impl Library {
    #[new]
    fn new(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let guard = Guard::new(same, &[(module.clone(), WATCHED)])?;
        let tables = Tables::new(module)?;
        Ok(Self(Some(Core { guard, tables })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.guard.traverse(&visit)?;
            core.tables.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Removes binary `\pict` groups from an exact string without surrogates.
    fn remove_pict_groups<'py>(
        &self,
        rtf_text: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyString>>> {
        finish(
            self.core()
                .and_then(|core| core.remove_pict_groups(rtf_text)),
        )
    }

    /// Converts RTF text to plain text, or returns `None` when Python must run.
    fn convert<'py>(
        &self,
        text: &Bound<'py, PyAny>,
        encoding: &Bound<'py, PyAny>,
        errors: &Bound<'py, PyAny>,
        unprepared: bool,
    ) -> PyResult<Option<Bound<'py, PyString>>> {
        finish(
            self.core()
                .and_then(|core| core.convert(text, encoding, errors, unprepared)),
        )
    }
}

impl Library {
    fn core(&self) -> Found<&Core> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl Core {
    fn remove_pict_groups<'py>(&self, rtf_text: &Bound<'py, PyAny>) -> Found<Bound<'py, PyString>> {
        let py = rtf_text.py();
        let py_str = rtf_text
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        let text = py_str.to_cow().map_err(|_| Stop::NotMine)?;
        self.guard.check(py)?;
        if !text.contains("\\pict") || !text.contains("\\bin") {
            return Ok(py_str.clone());
        }
        let cleaned = run_maybe_detached(py, text.len(), || {
            let mut watch = Watch::default();
            pictures::remove_pict_groups(&text, &mut Some(&mut watch))
        })?;
        Ok(PyString::new(py, &cleaned))
    }

    fn convert<'py>(
        &self,
        text: &Bound<'py, PyAny>,
        encoding: &Bound<'py, PyAny>,
        errors: &Bound<'py, PyAny>,
        unprepared: bool,
    ) -> Found<Bound<'py, PyString>> {
        let py = text.py();
        let text_str = text.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        let encoding_str = encoding
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        let errors_str = errors.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        let text_cow = text_str.to_cow().map_err(|_| Stop::NotMine)?;
        let _ = encoding_str.to_cow().map_err(|_| Stop::NotMine)?;
        let errors_cow = errors_str.to_cow().map_err(|_| Stop::NotMine)?;
        if !matches!(errors_cow.as_ref(), "strict" | "ignore" | "replace") {
            return Err(Stop::NotMine);
        }
        self.guard.check(py)?;
        self.tables.unchanged(py)?;

        let prepared = run_maybe_detached(py, text_cow.len(), || {
            let mut watch = Watch::default();
            state::convert_phase1(
                &text_cow,
                &self.tables.rust,
                unprepared,
                &mut Some(&mut watch),
            )
        })?;
        finish_phase2(py, prepared, &self.tables, encoding_str, errors_str)
    }
}

fn run_maybe_detached<T: Send>(py: Python<'_>, len: usize, work: impl FnOnce() -> T + Send) -> T {
    if len > DETACH_THRESHOLD {
        py.detach(work)
    } else {
        work()
    }
}
