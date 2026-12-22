//! Notices changes to a class.

use pyo3::prelude::*;
use pyo3::types::PyDict;

type Entry = (Py<PyAny>, Py<PyAny>);

/// The contents of a dictionary at the time this was made.
#[pyclass(frozen)]
pub struct Contents {
    dict: Py<PyDict>,
    entries: Vec<Entry>,
    ignored: Vec<Py<PyAny>>,
}

#[pymethods]
impl Contents {
    #[new]
    fn new(dict: Bound<'_, PyDict>, ignored: Vec<Py<PyAny>>) -> Self {
        let entries = dict
            .iter()
            .filter(|(key, _)| !is_in(key, &ignored))
            .map(|(key, value)| (key.unbind(), value.unbind()))
            .collect();
        Self {
            dict: dict.unbind(),
            entries,
            ignored,
        }
    }

    /// Tell whether the dictionary still has the same objects in the same order, apart from the
    /// ignored names.
    fn are_same(&self, py: Python<'_>) -> bool {
        let mut entries = self.entries.iter();
        self.dict.bind(py).iter().all(|(key, value)| {
            let is_same = entries
                .as_slice()
                .first()
                .is_some_and(|old| key.is(&old.0) && value.is(&old.1));
            if is_same {
                entries.next();
            }
            is_same || is_in(&key, &self.ignored)
        }) && entries.len() == 0
    }
}

fn is_in(key: &Bound<'_, PyAny>, names: &[Py<PyAny>]) -> bool {
    names.iter().any(|name| key.is(name))
}
