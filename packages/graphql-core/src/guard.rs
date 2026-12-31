//! Notices when a program has changed something that the Rust code repeats.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::stop::{Found, Stop};

/// The names of a module or a class, and what they stood for when the library was loaded.
#[derive(Debug)]
struct Names {
    live: Py<PyAny>,
    /// The plain dictionary behind `live`, which is quicker to read.
    table: Py<PyAny>,
    saved: Py<PyAny>,
    /// How many names there are. A new one can hide a function of Python itself.
    count: AtomicUsize,
    /// The names that matter, with their values.
    wanted: Vec<(Py<PyString>, Py<PyAny>)>,
}

/// Finds the dictionary that the read-only view of a class shows, or returns the view.
fn table<'py>(live: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if live.is_exact_instance_of::<PyDict>() {
        return Ok(live.clone());
    }
    let behind = live
        .py()
        .import("gc")?
        .call_method1("get_referents", (live,))?;
    if behind.len()? == 1 {
        let only = behind.get_item(0)?;
        if only.is_exact_instance_of::<PyDict>() {
            return Ok(only);
        }
    }
    Ok(live.clone())
}

impl Names {
    fn new(owner: &Bound<'_, PyAny>, wanted: &[&str]) -> PyResult<Self> {
        let py = owner.py();
        let live = owner.getattr("__dict__")?;
        let wanted = wanted
            .iter()
            .map(|name| {
                let name = PyString::intern(py, name);
                Ok((name.clone().unbind(), live.get_item(name)?.unbind()))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            saved: live.call_method0("copy")?.unbind(),
            count: AtomicUsize::new(live.len()?),
            table: table(&live)?.unbind(),
            live: live.unbind(),
            wanted,
        })
    }

    fn is_unchanged(&self, py: Python<'_>) -> PyResult<bool> {
        let count = self.count.load(Ordering::Relaxed);
        if let Ok(table) = self.table.bind(py).cast_exact::<PyDict>() {
            for (name, value) in &self.wanted {
                if !table.get_item(name)?.is_some_and(|now| now.is(value)) {
                    return Ok(false);
                }
            }
            return Ok(table.len() == count);
        }
        let live = self.live.bind(py);
        for (name, value) in &self.wanted {
            if !live.get_item(name)?.is(value) {
                return Ok(false);
            }
        }
        Ok(live.len()? == count)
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
        visit.call(&self.table)?;
        visit.call(&self.saved)?;
        for (_, value) in &self.wanted {
            visit.call(value)?;
        }
        Ok(())
    }
}

/// The modules and classes that one fast road repeats.
#[derive(Debug)]
pub struct Guard {
    same: Py<PyAny>,
    names: Vec<Names>,
}

impl Guard {
    /// `owners` are modules or classes, each with the names that the Rust code repeats.
    pub fn new(same: &Bound<'_, PyAny>, owners: &[(Bound<'_, PyAny>, &[&str])]) -> PyResult<Self> {
        Ok(Self {
            same: same.clone().unbind(),
            names: owners
                .iter()
                .map(|(owner, wanted)| Names::new(owner, wanted))
                .collect::<PyResult<_>>()?,
        })
    }

    /// Ends the fast road if one of the names stands for something else now.
    pub fn check(&self, py: Python<'_>) -> Found<()> {
        let same = self.same.bind(py);
        self.names.iter().try_for_each(|names| names.check(same))
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.same)?;
        self.names
            .iter()
            .try_for_each(|names| names.traverse(visit))
    }
}
