//! Token types as small numbers.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use pyo3::prelude::*;

/// The number of a Python token type.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Kind(pub u32);

#[derive(Default)]
struct Known {
    numbers: HashMap<usize, u32>,
    objects: Vec<Py<PyAny>>,
}

fn known() -> &'static Mutex<Known> {
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    KNOWN.get_or_init(Mutex::default)
}

impl Kind {
    /// The kind of a token type from the rules of a lexer. It is kept forever, like the token types themselves.
    pub fn of(object: &Bound<'_, PyAny>) -> Self {
        let mut known = known().lock().unwrap_or_else(PoisonError::into_inner);
        let next = u32::try_from(known.objects.len()).unwrap_or(u32::MAX);
        let number = *known
            .numbers
            .entry(object.as_ptr() as usize)
            .or_insert(next);
        if number == next {
            known.objects.push(object.clone().unbind());
        }
        Self(number)
    }

    /// A type from the module `token`.
    pub fn named(py: Python<'_>, name: &str) -> PyResult<Self> {
        let object = py.import("oxiport_pygments.token")?.getattr(name)?;
        Ok(Self::of(&object))
    }

    /// The Python token type.
    pub fn object(self, py: Python<'_>) -> Py<PyAny> {
        let known = known().lock().unwrap_or_else(PoisonError::into_inner);
        known
            .objects
            .get(self.0 as usize)
            .map_or_else(|| py.None(), |object| object.clone_ref(py))
    }
}

/// The Python objects of the kinds that one iterator has met.
#[derive(Default)]
pub struct Kinds(Vec<Option<Py<PyAny>>>);

impl Kinds {
    pub fn object<'a>(&'a mut self, py: Python<'_>, kind: Kind) -> &'a Py<PyAny> {
        let index = kind.0 as usize;
        if index >= self.0.len() {
            self.0.resize_with(index + 1, || None);
        }
        self.0[index].get_or_insert_with(|| kind.object(py))
    }
}
