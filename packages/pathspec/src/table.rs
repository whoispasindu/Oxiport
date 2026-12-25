//! Remembers the patterns of each backend for as long as it exists.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pyo3::prelude::*;
use pyo3::types::{PyCFunction, PyWeakrefMethods, PyWeakrefReference};

use crate::spec::Spec;

/// A backend and its patterns. Without patterns, the original code does the work.
#[derive(Debug)]
struct Entry {
    backend: Py<PyWeakrefReference>,
    spec: Option<Arc<Spec>>,
}

type Entries = BTreeMap<usize, Entry>;

/// All backends that were used.
#[derive(Debug, Default)]
pub struct Table(Arc<Mutex<Entries>>);

fn open(entries: &Mutex<Entries>) -> MutexGuard<'_, Entries> {
    entries.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Table {
    /// The patterns of a backend, if it was used before.
    pub fn get(&self, backend: &Bound<'_, PyAny>) -> Option<Option<Arc<Spec>>> {
        let (known, spec) = {
            let entries = open(&self.0);
            let entry = entries.get(&(backend.as_ptr() as usize))?;
            (entry.backend.clone_ref(backend.py()), entry.spec.clone())
        };
        let known = known.bind(backend.py()).upgrade()?;
        known.is(backend).then_some(spec)
    }

    /// Keeps the patterns of a backend until it is gone.
    pub fn set(&self, backend: &Bound<'_, PyAny>, spec: Option<Arc<Spec>>) -> PyResult<()> {
        let py = backend.py();
        let key = backend.as_ptr() as usize;
        let entries = Arc::downgrade(&self.0);
        let forget = PyCFunction::new_closure(py, None, None, move |arguments, _| {
            let gone = arguments.get_item(0).map(|gone| gone.as_ptr());
            let Some(entries) = entries.upgrade() else {
                return;
            };
            let mut entries = open(&entries);
            let is_own = |entry: &Entry| gone.is_ok_and(|gone| gone == entry.backend.as_ptr());
            let old = entries.get(&key).is_some_and(is_own);
            let old = old.then(|| entries.remove(&key));
            drop(entries);
            drop(old);
        })?;
        let backend = PyWeakrefReference::new_with(backend, forget)?.unbind();
        let old = open(&self.0).insert(key, Entry { backend, spec });
        drop(old);
        Ok(())
    }
}
