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

    /// Leaves the work to the original code if there is a change. `is_same` tells whether Python itself made it.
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

/// The names that the guard reads.
pub struct Modules<'a, 'py> {
    /// `main.py`, `LinkifyIt`, `_Candidate`, `Match` and `re`.
    pub main: &'a Bound<'py, PyAny>,
    pub linkify: &'a Bound<'py, PyAny>,
    pub candidate: &'a Bound<'py, PyAny>,
    pub found: &'a Bound<'py, PyAny>,
    pub re: &'a Bound<'py, PyAny>,
}

/// Everything that is watched.
#[derive(Debug)]
pub struct Guard {
    /// For `pretest`.
    quick: [Names; 3],
    /// For finding links.
    scan: [Names; 4],
    /// For making a `Match`.
    make: [Names; 3],
    is_same: Py<PyAny>,
}

impl Guard {
    pub fn new(modules: &Modules<'_, '_>, is_same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let Modules {
            main,
            linkify,
            candidate,
            found,
            re,
        } = *modules;
        let scan_main = [
            "re",
            "MAX_LENGTH",
            "_choose",
            "_at",
            "_index_of",
            "_Candidate",
        ];
        let scan_class = [
            "test_schema_at",
            "_validate_http",
            "_validate_double_slash",
            "_validate_mailto",
        ];
        Ok(Self {
            quick: [
                Names::new(main, &["re"])?,
                Names::new(linkify, &[])?,
                Names::new(re, &["search"])?,
            ],
            scan: [
                Names::new(main, &scan_main)?,
                Names::new(linkify, &scan_class)?,
                Names::new(re, &["search", "finditer", "match", "compile"])?,
                Names::new(candidate, &["__init__"])?,
            ],
            make: [
                Names::new(main, &["Match"])?,
                Names::new(linkify, &["_create_match", "normalize"])?,
                Names::new(found, &["__init__"])?,
            ],
            is_same: is_same.clone().unbind(),
        })
    }

    fn check(&self, py: Python<'_>, all: &[Names]) -> Found<()> {
        let is_same = self.is_same.bind(py);
        all.iter().try_for_each(|names| names.check(is_same))
    }

    pub fn check_quick(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.quick)
    }

    pub fn check_scan(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.scan)
    }

    /// Whether a `Match` can be made here.
    pub fn can_make(&self, py: Python<'_>) -> Found<bool> {
        match self.check(py, &self.make) {
            Ok(()) => Ok(true),
            Err(Stop::NotMine) => Ok(false),
            Err(raised) => Err(raised),
        }
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let all = self.quick.iter().chain(&self.scan).chain(&self.make);
        for names in all {
            names.traverse(visit)?;
        }
        visit.call(&self.is_same)
    }
}
