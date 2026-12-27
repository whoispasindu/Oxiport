//! Notices when a program has changed something that the Rust code repeats.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;

use crate::stop::{Found, Stop};

/// The names of a module or a class, and what they stood for when the library was loaded.
#[derive(Debug)]
struct Names {
    live: Py<PyAny>,
    saved: Py<PyAny>,
    /// How many names there are. A new one can hide a function of Python itself.
    count: AtomicUsize,
    /// The names that matter, with their values.
    wanted: Vec<(Py<PyAny>, Py<PyAny>)>,
}

impl Names {
    fn new(live: &Bound<'_, PyAny>, wanted: &[Py<PyAny>]) -> PyResult<Self> {
        let wanted = wanted
            .iter()
            .map(|name| Ok((name.clone_ref(live.py()), live.get_item(name)?.unbind())))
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
        for (name, value) in &self.wanted {
            visit.call(name)?;
            visit.call(value)?;
        }
        Ok(())
    }
}

pub(crate) struct Guard(Vec<Names>);

pub(crate) type Group = Vec<(Py<PyAny>, Vec<Py<PyAny>>)>;
impl Guard {
    pub fn new(py: Python<'_>, group: Group) -> PyResult<Self> {
        group
            .into_iter()
            .map(|(live, names)| Names::new(live.bind(py), &names))
            .collect::<PyResult<_>>()
            .map(Self)
    }

    pub fn check(&self, same: &Bound<'_, PyAny>) -> Found<()> {
        self.0.iter().try_for_each(|n| n.check(same))
    }

    pub fn traverse(&self, v: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.0.iter().try_for_each(|n| n.traverse(v))
    }
}
