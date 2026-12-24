//! Notices when a program has changed something that the Rust code repeats.

use std::cell::Cell;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFrozenSet, PySet};

use crate::stop::{Found, Stop};
use crate::tree::Class;

/// The names of a module or a class, and what they stood for when the library was loaded.
#[derive(Debug)]
struct Names {
    live: Py<PyAny>,
    saved: Py<PyAny>,
    /// Sets and dictionaries with these names, and copies of them.
    contents: Vec<(Py<PyAny>, Py<PyAny>)>,
}

/// A copy of a set or a dictionary.
fn copy<'py>(value: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    if let Ok(dict) = value.cast_exact::<PyDict>() {
        return Ok(Some(dict.copy()?.into_any()));
    }
    if let Ok(set) = value.cast_exact::<PySet>() {
        let items = set.iter().collect::<Vec<_>>();
        return Ok(Some(PyFrozenSet::new(value.py(), items)?.into_any()));
    }
    Ok(None)
}

impl Names {
    fn new(live: &Bound<'_, PyAny>) -> PyResult<Self> {
        let saved = live.call_method0("copy")?.cast_into::<PyDict>()?;
        let mut contents = Vec::new();
        for (name, value) in &saved {
            if name.extract::<String>()?.starts_with("__") {
                continue;
            }
            if let Some(copy) = copy(&value)? {
                contents.push((value.unbind(), copy.unbind()));
            }
        }
        Ok(Self {
            live: live.clone().unbind(),
            saved: saved.into_any().unbind(),
            contents,
        })
    }

    /// Leaves the work to the original code if there is a change. `is_same` tells whether Python itself made it.
    fn check(&self, is_same: &Bound<'_, PyAny>) -> Found<()> {
        let py = is_same.py();
        for (live, copy) in &self.contents {
            if !matches!(live.bind(py).eq(copy), Ok(true)) {
                return Err(Stop::NotMine);
            }
        }
        if matches!(self.live.bind(py).eq(&self.saved), Ok(true)) {
            return Ok(());
        }
        match is_same.call1((&self.live, &self.saved))?.is_truthy()? {
            true => Ok(()),
            false => Err(Stop::NotMine),
        }
    }

    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.live)?;
        visit.call(&self.saved)?;
        for (live, copy) in &self.contents {
            visit.call(live)?;
            visit.call(copy)?;
        }
        Ok(())
    }
}

/// Everything that is watched.
#[derive(Debug)]
pub struct Guard {
    /// What all work needs.
    nodes: Vec<Names>,
    reading: Vec<Names>,
    writing: Vec<Names>,
    classes: Vec<Names>,
    is_same: Py<PyAny>,
}

/// The classes that are known to be as they were in one call, one bit each.
#[derive(Debug, Default)]
pub struct Checked(Cell<u64>);

impl Guard {
    /// Gets the names of modules and classes that all work needs, that reading needs, and that writing needs.
    pub fn new(
        [nodes, reading, writing]: [Vec<Bound<'_, PyAny>>; 3],
        classes: &[Bound<'_, PyAny>],
        is_same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let all = |names: Vec<Bound<'_, PyAny>>| {
            let names = names.iter().map(Names::new);
            names.collect::<PyResult<Vec<_>>>()
        };
        Ok(Self {
            nodes: all(nodes)?,
            reading: all(reading)?,
            writing: all(writing)?,
            classes: classes
                .iter()
                .map(|class| Names::new(&class.getattr("__dict__")?))
                .collect::<PyResult<_>>()?,
            is_same: is_same.clone().unbind(),
        })
    }

    fn check(&self, py: Python<'_>, own: &[Names]) -> Found<()> {
        let is_same = self.is_same.bind(py);
        self.nodes
            .iter()
            .chain(own)
            .try_for_each(|names| names.check(is_same))
    }

    /// Checks what making a tree needs.
    pub fn check_reading(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.reading)
    }

    /// Checks what writing C needs.
    pub fn check_writing(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.writing)
    }

    /// Checks a class before its first use.
    pub fn check_class(&self, py: Python<'_>, class: Class, checked: &Checked) -> Found<()> {
        let at = class as usize;
        if checked.0.get() & (1 << at) == 0 {
            let names = self.classes.get(at).ok_or(Stop::NotMine)?;
            names.check(self.is_same.bind(py))?;
            checked.0.set(checked.0.get() | 1 << at);
        }
        Ok(())
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let modules = self.nodes.iter().chain(&self.reading).chain(&self.writing);
        for names in modules.chain(&self.classes) {
            names.traverse(visit)?;
        }
        visit.call(&self.is_same)
    }
}
