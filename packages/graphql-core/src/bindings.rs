//! Guard the bindings and check for in-place edits to dispatch tables.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::guard::Guard;
use crate::stop::{Found, Stop::NotMine};

#[derive(Debug)]
pub struct Road {
    guard: Guard,
    tables: Vec<(Py<PyDict>, Py<PyDict>)>,
}

type Owners<'py> = Vec<(Bound<'py, PyAny>, Vec<String>)>;

impl Road {
    pub fn new(same: &Bound<'_, PyAny>, spec: &Bound<'_, PyAny>) -> PyResult<Self> {
        let (owners, tables): (Owners<'_>, Vec<Bound<'_, PyDict>>) = spec.extract()?;
        let names: Vec<Vec<_>> = owners
            .iter()
            .map(|(_, keys)| keys.iter().map(String::as_str).collect())
            .collect();
        let watched: Vec<_> = owners
            .iter()
            .zip(&names)
            .map(|((owner, _), keys)| (owner.clone(), keys.as_slice()))
            .collect();
        let guard = Guard::new(same, &watched)?;
        let tables = tables
            .into_iter()
            .map(|live| {
                let saved = live.copy()?;
                Ok((live.unbind(), saved.unbind()))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self { guard, tables })
    }

    pub fn check(&self, py: Python<'_>) -> Found<()> {
        self.guard.check(py)?;
        for (live, saved) in &self.tables {
            let live = live.bind(py);
            let saved = saved.bind(py);
            if live.len() != saved.len() {
                return Err(NotMine);
            }
            for (key, value) in saved.iter() {
                if !live.get_item(key)?.is_some_and(|item| item.is(&value)) {
                    return Err(NotMine);
                }
            }
        }
        Ok(())
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.guard.traverse(visit)?;
        for (live, saved) in &self.tables {
            visit.call(live)?;
            visit.call(saved)?;
        }
        Ok(())
    }
}
