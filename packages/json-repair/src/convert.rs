//! Python objects for the values.

use std::collections::HashMap;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyString};

use crate::cursor::Note;
use crate::text::Text;
use crate::value::Value;

/// Makes Python objects, and uses the same object for a key each time.
pub struct Maker<'py, 'a> {
    py: Python<'py>,
    keys: HashMap<&'a Text, Bound<'py, PyString>>,
}

impl<'py, 'a> Maker<'py, 'a> {
    /// Starts without keys.
    pub fn new(py: Python<'py>) -> Self {
        Self {
            py,
            keys: HashMap::new(),
        }
    }

    /// The Python object for a value.
    pub fn make(&mut self, value: &'a Value) -> PyResult<Bound<'py, PyAny>> {
        let py = self.py;
        Ok(match value {
            Value::Null => py.None().into_bound(py),
            Value::Bool(value) => value.into_pyobject(py)?.to_owned().into_any(),
            Value::Int(number) => number.into_pyobject(py)?.into_any(),
            Value::Long(digits) => py.get_type::<PyInt>().call1((digits,))?,
            Value::Float(number) => number.into_pyobject(py)?.into_any(),
            Value::Text(text) => text.to_python(py)?.into_any(),
            Value::List(items) => {
                let list = PyList::empty(py);
                for item in items {
                    list.append(self.make(item)?)?;
                }
                list.into_any()
            }
            Value::Dict(entries) => {
                let dict = PyDict::new(py);
                for (key, item) in entries.entries() {
                    let item = self.make(item)?;
                    dict.set_item(self.key(key)?, item)?;
                }
                dict.into_any()
            }
        })
    }

    fn key(&mut self, text: &'a Text) -> PyResult<Bound<'py, PyString>> {
        if let Some(key) = self.keys.get(text) {
            return Ok(key.clone());
        }
        let key = text.to_python(self.py)?;
        self.keys.insert(text, key.clone());
        Ok(key)
    }
}

/// The list of repairs for Python.
pub fn list_notes<'py>(py: Python<'py>, notes: &[Note]) -> PyResult<Bound<'py, PyList>> {
    let list = PyList::empty(py);
    let mut texts: HashMap<&str, Bound<'py, PyString>> = HashMap::new();
    for note in notes {
        let entry = PyDict::new(py);
        let text = texts
            .entry(&note.text)
            .or_insert_with(|| PyString::new(py, &note.text));
        entry.set_item(intern!(py, "text"), &*text)?;
        entry.set_item(intern!(py, "context"), note.context.to_python(py)?)?;
        list.append(entry)?;
    }
    Ok(list)
}
