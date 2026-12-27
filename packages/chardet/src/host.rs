//! What only Python can tell: rare names, codecs that keep a state, and new characters.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBytes, PyDict, PyString};

use crate::tables::Id;

/// Other Python threads may run while more bytes than this are worked on.
const SMALL: usize = 1 << 16;

/// Python, and the bytes that are looked at.
pub struct Host<'a, 'py> {
    pub py: Python<'py>,
    pub data: &'a Bound<'py, PyBytes>,
}

impl<'py> Host<'_, 'py> {
    /// Does work on a number of bytes, and lets other Python threads run during long work.
    pub fn free<T: Send>(&self, size: usize, work: impl Send + FnOnce() -> T) -> PyResult<T> {
        if size < SMALL {
            return Ok(work());
        }
        let result = self.py.detach(work);
        self.py.check_signals()?;
        Ok(result)
    }

    /// Returns the encoding that Python knows under a name.
    pub fn lookup(&self, name: &str) -> PyResult<Option<Id>> {
        static LOOKUP: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let found = LOOKUP
            .import(self.py, "oxiport_chardet.registry", "lookup_encoding")?
            .call1((name,))?;
        self.id(&found)
    }

    fn id(&self, name: &Bound<'py, PyAny>) -> PyResult<Option<Id>> {
        if name.is_none() {
            return Ok(None);
        }
        Ok(Id::labelled(&name.cast::<PyString>()?.to_cow()?))
    }

    /// Whether Python can decode the bytes, except for an unfinished character at the end.
    pub fn decodes(&self, encoding: Id) -> PyResult<bool> {
        static DECODES: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        DECODES
            .import(self.py, "oxiport_chardet._utils", "decodes_without_error")?
            .call1((self.data, encoding.info().name))?
            .extract()
    }

    /// Whether the bytes are ASCII text and an unfinished character.
    pub fn is_unfinished(&self, encoding: Id) -> PyResult<bool> {
        static UNFINISHED: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let name = "dangling_tail_with_ascii_prefix";
        UNFINISHED
            .import(self.py, "oxiport_chardet._utils", name)?
            .call1((self.data, encoding.info().name))?
            .extract()
    }

    /// Whether the bytes can be decoded with the encoding, and with the one that users see.
    pub fn decodes_completely(&self, encoding: Id) -> PyResult<bool> {
        static COMPLETE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let module = "oxiport_chardet.output_names";
        let options = PyDict::new(self.py);
        options.set_item("complete", true)?;
        COMPLETE
            .import(self.py, module, "decodes_under_public_name")?
            .call((self.data, encoding.info().name), Some(&options))?
            .extract()
    }

    /// Returns some of the bytes as UTF-8.
    pub fn to_utf8(&self, data: &[u8], encoding: Id) -> PyResult<Option<Vec<u8>>> {
        static TO_UTF8: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        TO_UTF8
            .import(self.py, "oxiport_chardet.pipeline.language", "_to_utf8")?
            .call1((PyBytes::new(self.py, data), encoding.info().name))?
            .extract()
    }

    /// Returns the category of a character.
    pub fn category(&self, character: char) -> PyResult<String> {
        static CATEGORY: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        CATEGORY
            .import(self.py, "unicodedata", "category")?
            .call1((character,))?
            .extract()
    }
}
