//! Notices changes to classes.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

type Entry = (Py<PyAny>, Py<PyAny>);

/// The contents of some dictionaries at the time this was made.
#[pyclass(frozen)]
pub struct Contents {
    dicts: Vec<(Py<PyDict>, Vec<Entry>)>,
    ignored: Vec<Py<PyAny>>,
}

#[pymethods]
impl Contents {
    #[new]
    fn new(dicts: &Bound<'_, PyList>, ignored: Vec<Py<PyAny>>) -> PyResult<Self> {
        let copy = |dict: Bound<'_, PyAny>| {
            let dict = dict.cast_into::<PyDict>()?;
            let entries = dict
                .iter()
                .filter(|(key, _)| !is_in(key, &ignored))
                .map(|(key, value)| (key.unbind(), value.unbind()))
                .collect();
            Ok((dict.unbind(), entries))
        };
        Ok(Self {
            dicts: dicts.iter().map(copy).collect::<PyResult<_>>()?,
            ignored,
        })
    }

    /// Tell whether the first `count` dictionaries still have the same objects in the same order,
    /// apart from the ignored names.
    fn are_same(&self, py: Python<'_>, count: usize) -> bool {
        self.dicts.iter().take(count).all(|(dict, entries)| {
            let mut entries = entries.iter();
            dict.bind(py).iter().all(|(key, value)| {
                let is_same = entries
                    .as_slice()
                    .first()
                    .is_some_and(|old| key.is(&old.0) && value.is(&old.1));
                if is_same {
                    entries.next();
                }
                is_same || is_in(&key, &self.ignored)
            }) && entries.len() == 0
        })
    }
}

fn is_in(key: &Bound<'_, PyAny>, names: &[Py<PyAny>]) -> bool {
    names.iter().any(|name| key.is(name))
}
