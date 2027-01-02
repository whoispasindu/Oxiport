//! Tracks one Python module or class namespace dictionary for monkeypatching.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::stop::{Found, Stop};

/// The names of a module or a class, and what they stood for when the library was loaded.
#[derive(Debug)]
pub struct Names {
    live: Py<PyAny>,
    saved: Py<PyAny>,
    /// How many names there are. A new one can hide a function of Python itself.
    count: AtomicUsize,
    /// The names that matter, with their values.
    wanted: Vec<(Py<PyString>, Py<PyAny>)>,
}

impl Names {
    /// Captures a snapshot of `live` and the expected bindings for `wanted`.
    pub fn new(live: &Bound<'_, PyAny>, wanted: &[&str]) -> PyResult<Self> {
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

    /// Watch every class binding except metadata Python may generate lazily.
    pub fn class(module: &Bound<'_, PyAny>, name: &str) -> PyResult<Self> {
        let live = super::groups::dict_of(module, name)?;
        let keys = live.call_method0("copy")?.call_method0("keys")?;
        let keys = keys
            .try_iter()?
            .map(|k| k?.extract::<String>())
            .collect::<PyResult<Vec<_>>>()?;
        let wanted = keys
            .iter()
            .map(String::as_str)
            .filter(|k| {
                !matches!(
                    *k,
                    "__annotations__"
                        | "__annotate__"
                        | "__annotate_func__"
                        | "__annotations_cache__"
                        | "__conditional_annotations__"
                        | "__doc__"
                        | "__slotnames__"
                        | "__warningregistry__"
                )
            })
            .collect::<Vec<_>>();
        Self::new(&live, &wanted)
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

    /// Declines when any watched name changed or an unexpected name appeared.
    pub fn check(&self, is_same: &Bound<'_, PyAny>) -> Found<()> {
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

    /// Visits all stored Python references for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.live)?;
        visit.call(&self.saved)?;
        for (_, value) in &self.wanted {
            visit.call(value)?;
        }
        Ok(())
    }
}
