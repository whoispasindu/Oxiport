//! Notices when a program has changed something that the Rust code repeats.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::stop::{Found, Stop};

/// The names of a module or a dictionary, and what they stood for when they were first watched.
#[derive(Debug)]
pub struct Names {
    live: Py<PyDict>,
    saved: Py<PyDict>,
    /// How many names there are. A new one can hide a function of Python itself.
    count: AtomicUsize,
    /// The names that matter, with their values.
    wanted: Vec<(Py<PyString>, Py<PyAny>)>,
}

impl Names {
    pub fn new(live: &Bound<'_, PyDict>, wanted: &[&str]) -> Found<Self> {
        let py = live.py();
        let wanted = wanted
            .iter()
            .map(|name| {
                let name = PyString::intern(py, name);
                let value = live.get_item(&name)?.ok_or(Stop::NotMine)?;
                Ok((name.unbind(), value.unbind()))
            })
            .collect::<Found<_>>()?;
        Ok(Self {
            live: live.clone().unbind(),
            saved: live.copy()?.unbind(),
            count: AtomicUsize::new(live.len()),
            wanted,
        })
    }

    /// The value that a wanted name had.
    pub fn value<'py>(&self, py: Python<'py>, name: &str) -> Found<Bound<'py, PyAny>> {
        for (wanted, value) in &self.wanted {
            if wanted.bind(py).to_cow()? == name {
                return Ok(value.bind(py).clone());
            }
        }
        Err(Stop::NotMine)
    }

    fn is_unchanged(&self, py: Python<'_>) -> PyResult<bool> {
        let live = self.live.bind(py);
        for (name, value) in &self.wanted {
            if !live.get_item(name)?.is_some_and(|now| now.is(value)) {
                return Ok(false);
            }
        }
        Ok(live.len() == self.count.load(Ordering::Relaxed))
    }

    /// Leaves the work to the original code if there is a change. `is_same` tells whether Python itself made it.
    pub fn check(&self, is_same: &Bound<'_, PyAny>) -> Found<()> {
        let py = is_same.py();
        if self.is_unchanged(py)? {
            return Ok(());
        }
        let count = self.live.bind(py).len();
        if !is_same.call1((&self.live, &self.saved))?.is_truthy()? {
            return Err(Stop::NotMine);
        }
        self.count.store(count, Ordering::Relaxed);
        Ok(())
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.live)?;
        visit.call(&self.saved)?;
        for (_, value) in &self.wanted {
            visit.call(value)?;
        }
        Ok(())
    }
}
