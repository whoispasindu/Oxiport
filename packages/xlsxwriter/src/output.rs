//! Text on its way to a file.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyDict;

/// How much text is collected before the file gets it.
const SIZE: usize = 1 << 18;

/// A file, and text that it does not have yet.
#[derive(Debug)]
pub struct Output<'py> {
    file: Bound<'py, PyAny>,
    pub text: String,
}

impl<'py> Output<'py> {
    /// Takes the attribute `fh`. Gives nothing for files with a class that is not in `classes`.
    pub fn new(names: &Bound<'py, PyDict>, classes: &[Py<PyAny>]) -> Option<Self> {
        let file = names.get_item(intern!(names.py(), "fh")).ok()??;
        let class = file.get_type_ptr().cast();
        classes
            .iter()
            .any(|known| known.as_ptr() == class)
            .then(|| Self {
                file,
                text: String::new(),
            })
    }

    /// Gives the file everything that is left.
    pub fn flush(&mut self) -> PyResult<()> {
        let py = self.file.py();
        py.check_signals()?;
        if !self.text.is_empty() {
            self.file
                .call_method1(intern!(py, "write"), (self.text.as_str(),))?;
            self.text.clear();
        }
        Ok(())
    }

    /// Gives the file the text if there is much of it.
    pub fn flush_if_full(&mut self) -> PyResult<()> {
        if self.text.len() < SIZE {
            return Ok(());
        }
        self.flush()
    }
}
