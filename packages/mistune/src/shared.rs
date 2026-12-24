//! Texts that many tokens have in common.

use std::sync::OnceLock;

use pyo3::prelude::*;
use pyo3::types::PyString;

/// A text that becomes one Python string, however often it is used.
#[derive(Debug)]
pub struct Shared {
    text: String,
    object: OnceLock<Py<PyString>>,
}

impl Shared {
    pub fn new(text: String) -> Self {
        Self {
            text,
            object: OnceLock::new(),
        }
    }

    /// Keeps a Python string. Gives nothing if it has half of a surrogate pair.
    pub fn from_object(object: &Bound<'_, PyString>) -> Option<Self> {
        let made = Self::new(object.extract().ok()?);
        made.object.get_or_init(|| object.clone().unbind());
        Some(made)
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn object<'py>(&self, py: Python<'py>) -> &Bound<'py, PyString> {
        self.object
            .get_or_init(|| PyString::new(py, &self.text).unbind())
            .bind(py)
    }
}
