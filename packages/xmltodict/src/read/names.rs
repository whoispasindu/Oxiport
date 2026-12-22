//! Remembers the Python strings of recent names.

use pyo3::prelude::*;

const SLOTS: usize = 128;

/// A small cache. A name that finds its slot taken takes it over.
pub struct Names<'py> {
    slots: Vec<Option<(String, Bound<'py, PyAny>)>>,
}

impl<'py> Names<'py> {
    /// Remembers nothing yet.
    pub fn new() -> Self {
        Self {
            slots: vec![None; SLOTS],
        }
    }

    /// The Python object for a name, made by `make` if it is not here.
    pub fn get(
        &mut self,
        name: &str,
        make: impl FnOnce() -> PyResult<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let Some(slot) = self.slots.get_mut(place(name)) else {
            return make();
        };
        match slot {
            Some((known, object)) if known == name => Ok(object.clone()),
            _ => {
                let object = make()?;
                *slot = Some((name.to_owned(), object.clone()));
                Ok(object)
            }
        }
    }
}

fn place(name: &str) -> usize {
    let bytes = name.as_bytes();
    let byte = |at: Option<&u8>| at.map_or(0, |&byte| usize::from(byte));
    let middle = byte(bytes.get(bytes.len() / 2));
    (bytes.len() * 7 + byte(bytes.first()) * 5 + middle * 3 + byte(bytes.last())) % SLOTS
}
