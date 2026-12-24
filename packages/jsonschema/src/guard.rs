//! Notices when a program has changed something that the Rust code repeats.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};
use pyo3::{PyTraverseError, PyVisit};

use crate::stop::{Found, Stop};
use crate::values::{items, text};

/// Names with the values that they had when the library was loaded.
#[derive(Debug, Default)]
pub struct Names {
    globals: Vec<(Py<PyDict>, Py<PyString>, Py<PyAny>)>,
    attributes: Vec<(Py<PyAny>, Py<PyString>, Py<PyAny>)>,
}

impl Names {
    /// Remembers global names of a module.
    pub fn add_globals(&mut self, module: &Bound<'_, PyAny>, names: &[&str]) -> PyResult<()> {
        let globals = module.getattr("__dict__")?.cast_into::<PyDict>()?;
        for name in names {
            let value = module.getattr(*name)?.unbind();
            let name = PyString::intern(module.py(), name).unbind();
            self.globals.push((globals.clone().unbind(), name, value));
        }
        Ok(())
    }

    /// Remembers attributes of a class.
    pub fn add_attributes(&mut self, owner: &Bound<'_, PyAny>, names: &[&str]) -> PyResult<()> {
        for name in names {
            let value = owner.getattr(*name)?.unbind();
            let name = PyString::intern(owner.py(), name).unbind();
            self.attributes.push((owner.clone().unbind(), name, value));
        }
        Ok(())
    }

    /// Stops the work if one of the names stands for something else now.
    pub fn check(&self, py: Python<'_>) -> Found<()> {
        for (globals, name, value) in &self.globals {
            let found = globals.bind(py).get_item(name)?;
            if !found.is_some_and(|found| found.is(value)) {
                return Err(Stop::Unsure);
            }
        }
        for (owner, name, value) in &self.attributes {
            if !owner.bind(py).getattr(name)?.is(value) {
                return Err(Stop::Unsure);
            }
        }
        Ok(())
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for (globals, _, value) in &self.globals {
            visit.call(globals)?;
            visit.call(value)?;
        }
        for (owner, _, value) in &self.attributes {
            visit.call(owner)?;
            visit.call(value)?;
        }
        Ok(())
    }
}

/// Notices new names in a module, which can hide the built-in functions there.
#[derive(Debug)]
pub struct Module {
    globals: Py<PyDict>,
    names: HashSet<String>,
    size: AtomicUsize,
}

impl Module {
    pub fn new(module: &Bound<'_, PyAny>) -> PyResult<Self> {
        let globals = module.getattr("__dict__")?.cast_into::<PyDict>()?;
        let names = globals.keys().extract::<Vec<String>>()?;
        Ok(Self {
            size: AtomicUsize::new(globals.len()),
            names: names.into_iter().collect(),
            globals: globals.unbind(),
        })
    }

    /// Stops the work if there are new names.
    pub fn check(&self, py: Python<'_>) -> Found<()> {
        let globals = self.globals.bind(py);
        if globals.len() == self.size.load(Ordering::Relaxed) {
            return Ok(());
        }
        for item in items(globals) {
            let (key, _) = item?;
            let name = text(&key).ok_or(Stop::Unsure)?.to_cow()?;
            if !name.starts_with("__") && !self.names.contains(&*name) {
                return Err(Stop::Unsure);
            }
        }
        self.size.store(globals.len(), Ordering::Relaxed);
        Ok(())
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.globals)
    }
}
