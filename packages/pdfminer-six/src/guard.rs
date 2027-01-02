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

    fn functions(live: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = live.py();
        let func_type = py.import("types")?.getattr("FunctionType")?;
        let mut wanted = Vec::new();
        for entry in live.call_method0("items")?.try_iter()? {
            let pair = entry?;
            let key = pair.get_item(0)?;
            let value = pair.get_item(1)?;
            if value.is_instance(&func_type)?
                && let Ok(name) = key.cast_exact::<PyString>()
            {
                wanted.push((name.clone().unbind(), value.unbind()));
            }
        }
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

/// Definitions captured as each module finishes loading.
#[pyclass(module = "oxiport_pdfminer._core")]
pub struct Guard {
    names: Vec<Names>,
    same: Option<Py<PyAny>>,
}

#[pymethods]
impl Guard {
    #[new]
    fn new(same: Py<PyAny>) -> Self {
        Self {
            names: Vec::new(),
            same: Some(same),
        }
    }
    fn watch(&mut self, live: &Bound<'_, PyAny>, keys: Vec<String>) -> PyResult<()> {
        let names = if keys.is_empty() {
            Names::functions(live)?
        } else {
            Names::new(live, &keys.iter().map(String::as_str).collect::<Vec<_>>())?
        };
        self.names.push(names);
        Ok(())
    }
    fn ready(&self, py: Python<'_>) -> PyResult<bool> {
        crate::stop::finish(self.check(py)).map(|made| made.is_some())
    }
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        for names in &self.names {
            names.traverse(&visit)?;
        }
        visit.call(&self.same)
    }
    fn __clear__(&mut self) {
        self.names.clear();
        self.same = None;
    }
}
impl Guard {
    pub fn check(&self, py: Python<'_>) -> Found<()> {
        let same = self.same.as_ref().ok_or(Stop::NotMine)?.bind(py);
        for names in &self.names {
            names.check(same)?;
        }
        Ok(())
    }
}
