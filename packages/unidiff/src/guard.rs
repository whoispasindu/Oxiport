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

/// Checks the Python bindings used by the parser and by the views.
#[derive(Debug)]
pub struct Guard {
    same: Py<PyAny>,
    module: Names,
    parse: Vec<Names>,
    views: Vec<Names>,
    count: Vec<Names>,
    aggregate: Vec<Names>,
    side: Vec<Names>,
}

impl Guard {
    pub fn new(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            same: same.clone().unbind(),
            module: Names::new(
                module,
                &[
                    "PatchSet",
                    "PatchedFile",
                    "Hunk",
                    "Line",
                    "PatchInfo",
                    "LINE_TYPE_ADDED",
                    "LINE_TYPE_REMOVED",
                    "LINE_TYPE_CONTEXT",
                    "LINE_TYPE_NO_NEWLINE",
                    "LINE_TYPE_EMPTY",
                ],
            )?,
            parse: Self::parse_names(module)?,
            views: Self::view_names(module)?,
            count: Self::count_names(module)?,
            aggregate: vec![
                Names::new(module, &["Hunk", "PatchedFile", "PatchSet"])?,
                Self::class(module, "Hunk", &["added", "removed"])?,
                Self::class(module, "PatchedFile", &["added", "removed"])?,
                Self::class(module, "PatchSet", &[])?,
            ],
            side: Self::side_names(module)?,
        })
    }

    fn parse_names(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
        let class = |name, wanted: &[&str]| {
            Names::new(&module.get_item(name)?.getattr("__dict__")?, wanted)
        };
        Ok(vec![
            Names::new(
                module,
                &[
                    "DEFAULT_ENCODING",
                    "DEV_NULL",
                    "LINE_VALUE_NO_NEWLINE",
                    "StringIO",
                    "RE_DIFF_GIT_DELETED_FILE",
                    "RE_DIFF_GIT_HEADER",
                    "RE_DIFF_GIT_HEADER_URI_LIKE",
                    "RE_DIFF_GIT_HEADER_NO_PREFIX",
                    "RE_DIFF_GIT_INDEX",
                    "RE_DIFF_GIT_NEW_FILE",
                    "RE_DIFF_GIT_NEW_MODE",
                    "RE_DIFF_GIT_OLD_MODE",
                    "RE_HUNK_BODY_LINE",
                    "RE_HUNK_EMPTY_BODY_LINE",
                    "RE_HUNK_HEADER",
                    "RE_SOURCE_FILENAME",
                    "RE_TARGET_FILENAME",
                    "RE_NO_NEWLINE_MARKER",
                    "RE_BINARY_DIFF",
                    "UnidiffParseError",
                    "RE_PATCH_FILE_PREFIX",
                    "SUBMODULE_FILE_MODE",
                    "SYMLINK_FILE_MODE",
                ],
            )?,
            class("PatchSet", &["__init__", "_parse", "_convert_string"])?,
            class(
                "PatchedFile",
                &[
                    "__init__",
                    "_parse_hunk",
                    "_add_no_newline_marker_to_last_hunk",
                    "_append_trailing_empty_line",
                ],
            )?,
            class("PatchInfo", &[])?,
            class("Hunk", &["__init__", "append"])?,
            class("Line", &["__init__", "__str__"])?,
        ])
    }

    fn view_names(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
        let class = |name, wanted: &[&str]| {
            Names::new(&module.get_item(name)?.getattr("__dict__")?, wanted)
        };
        Ok(vec![
            class("Line", &["__str__", "is_added", "is_removed", "is_context"])?,
            class(
                "Hunk",
                &[
                    "__str__",
                    "added",
                    "removed",
                    "source",
                    "target",
                    "source_lines",
                    "target_lines",
                ],
            )?,
            class("PatchedFile", &["__str__", "added", "removed"])?,
            class("PatchInfo", &["__str__"])?,
            class("PatchSet", &["__str__", "added", "removed"])?,
        ])
    }

    fn count_names(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
        Ok(vec![
            Names::new(module, &["Line", "LINE_TYPE_ADDED", "LINE_TYPE_REMOVED"])?,
            Self::class(module, "Line", &["is_added", "is_removed"])?,
            Self::class(module, "Hunk", &[])?,
        ])
    }

    fn side_names(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
        Ok(vec![
            Names::new(
                module,
                &[
                    "Line",
                    "LINE_TYPE_ADDED",
                    "LINE_TYPE_REMOVED",
                    "LINE_TYPE_CONTEXT",
                ],
            )?,
            Self::class(
                module,
                "Line",
                &["__str__", "is_added", "is_removed", "is_context"],
            )?,
            Self::class(module, "Hunk", &["source_lines", "target_lines"])?,
        ])
    }

    fn class(module: &Bound<'_, PyAny>, name: &str, wanted: &[&str]) -> PyResult<Names> {
        Names::new(&module.get_item(name)?.getattr("__dict__")?, wanted)
    }

    pub fn count(&self, py: Python<'_>, aggregate: bool) -> Found<()> {
        let same = self.same.bind(py);
        self.count.iter().try_for_each(|names| names.check(same))?;
        if aggregate {
            self.aggregate
                .iter()
                .try_for_each(|names| names.check(same))?;
        }
        Ok(())
    }

    pub fn side(&self, py: Python<'_>) -> Found<()> {
        self.side
            .iter()
            .try_for_each(|names| names.check(self.same.bind(py)))
    }

    pub fn parse(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.parse)
    }

    pub fn views(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.views)
    }

    fn check(&self, py: Python<'_>, names: &[Names]) -> Found<()> {
        let same = self.same.bind(py);
        self.module.check(same)?;
        names.iter().try_for_each(|names| names.check(same))
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.same)?;
        self.module.traverse(visit)?;
        for names in self
            .parse
            .iter()
            .chain(&self.views)
            .chain(&self.count)
            .chain(&self.aggregate)
            .chain(&self.side)
        {
            names.traverse(visit)?;
        }
        Ok(())
    }
}
