//! What to write around the tokens of each type.

use std::collections::HashMap;
use std::sync::Arc;

use pyo3::prelude::*;

use crate::kind::Kind;

/// Types that are not from the rules of a lexer are only remembered up to this number.
const MOST_OBJECTS: usize = 4096;

/// The texts before and after a token.
#[derive(Default, PartialEq, Eq)]
pub struct Marks {
    pub open: String,
    pub close: String,
}

/// The type of a token.
pub enum Type<'a, 'py> {
    Kind(Kind),
    Object(&'a Bound<'py, PyAny>),
}

/// Marks, None for a type that has none, or an error text that is no valid Unicode.
type Found = Option<Arc<Marks>>;

/// Asks Python for the marks of each type once.
pub struct Styles {
    pub ask: Py<PyAny>,
    of_kinds: Vec<Option<Found>>,
    of_objects: HashMap<usize, (Py<PyAny>, Found)>,
}

impl Styles {
    /// `ask` gets a type and returns the texts before and after its tokens, or None.
    pub fn new(ask: Py<PyAny>) -> Self {
        Self {
            ask,
            of_kinds: Vec::new(),
            of_objects: HashMap::new(),
        }
    }

    pub fn marks(&mut self, py: Python<'_>, kind: &Type<'_, '_>) -> PyResult<Found> {
        match kind {
            Type::Kind(kind) => {
                let index = kind.0 as usize;
                if let Some(Some(found)) = self.of_kinds.get(index) {
                    return Ok(found.clone());
                }
                let found = self.ask(kind.object(py).bind(py))?;
                if index >= self.of_kinds.len() {
                    self.of_kinds.resize(index + 1, None);
                }
                self.of_kinds[index] = Some(found.clone());
                Ok(found)
            }
            Type::Object(object) => {
                let address = object.as_ptr() as usize;
                if let Some((_, found)) = self.of_objects.get(&address) {
                    return Ok(found.clone());
                }
                let found = self.ask(object)?;
                if self.of_objects.len() < MOST_OBJECTS {
                    let known = ((*object).clone().unbind(), found.clone());
                    self.of_objects.insert(address, known);
                }
                Ok(found)
            }
        }
    }

    fn ask(&self, kind: &Bound<'_, PyAny>) -> PyResult<Found> {
        let found = self.ask.bind(kind.py()).call1((kind,))?;
        let marks: Option<(String, String)> = found.extract()?;
        Ok(marks.map(|(open, close)| Arc::new(Marks { open, close })))
    }
}
