//! The numbers of formats.

use std::collections::HashMap;

use pyo3::intern;
use pyo3::prelude::*;

/// The attribute `s` of cells, for each format that was needed.
#[derive(Debug)]
pub struct Styles<'a, 'py> {
    /// `Format`. The numbers of other classes are asked for each time.
    class: &'a Py<PyAny>,
    /// The formats stay here too, so that no other object gets their address.
    known: HashMap<usize, (Bound<'py, PyAny>, String)>,
}

impl<'a, 'py> Styles<'a, 'py> {
    pub fn new(class: &'a Py<PyAny>) -> Self {
        Self {
            class,
            known: HashMap::new(),
        }
    }

    /// Writes the attribute for a format.
    pub fn push(&mut self, text: &mut String, format: &Bound<'py, PyAny>) -> PyResult<()> {
        let address = format.as_ptr().addr();
        if let Some((_, attribute)) = self.known.get(&address) {
            text.push_str(attribute);
            return Ok(());
        }
        let index = format.call_method0(intern!(format.py(), "_get_xf_index"))?;
        let attribute = format!(" s=\"{}\"", index.str()?.to_cow()?);
        text.push_str(&attribute);
        if format.get_type_ptr().cast() == self.class.as_ptr() {
            self.known.insert(address, (format.clone(), attribute));
        }
        Ok(())
    }
}
