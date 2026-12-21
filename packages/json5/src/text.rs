//! Text that may hold lone surrogates, which Python strings allow and Rust strings do not.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyString};

/// UTF-8 in which surrogates are encoded like any other code point.
#[derive(Debug, Default, PartialEq, Eq, Hash)]
pub struct Text(Vec<u8>);

impl Text {
    /// Add ordinary text.
    pub fn push_str(&mut self, text: &str) {
        self.0.extend_from_slice(text.as_bytes());
    }

    /// Add other text.
    pub fn push_text(&mut self, text: &Self) {
        self.0.extend_from_slice(&text.0);
    }

    /// Add one character.
    pub fn push_char(&mut self, ch: char) {
        self.push_str(ch.encode_utf8(&mut [0; 4]));
    }

    /// Add the character with a 16-bit code, which may be a surrogate.
    pub fn push_unit(&mut self, unit: u16) {
        match char::from_u32(u32::from(unit)) {
            Some(ch) => self.push_char(ch),
            None => self.0.extend([
                0xED,
                0x80 | (unit >> 6 & 0x3F) as u8,
                0x80 | (unit & 0x3F) as u8,
            ]),
        }
    }

    /// Add a Python string.
    pub fn push_py(&mut self, text: &Bound<'_, PyString>) -> PyResult<()> {
        if let Ok(text) = text.to_cow() {
            self.push_str(&text);
        } else {
            let bytes = text.call_method1("encode", ("utf-8", "surrogatepass"))?;
            self.0
                .extend_from_slice(bytes.cast::<PyBytes>()?.as_bytes());
        }
        Ok(())
    }

    /// Make the Python string.
    pub fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyString>> {
        match std::str::from_utf8(&self.0) {
            Ok(text) => Ok(PyString::new(py, text)),
            Err(_) => PyString::from_encoded_object(
                &PyBytes::new(py, &self.0),
                Some(c"utf-8"),
                Some(c"surrogatepass"),
            ),
        }
    }
}

/// Make a `ValueError` whose message has a Python string in the middle.
pub fn value_error(before: &str, middle: &Bound<'_, PyString>, after: &str) -> PyResult<PyErr> {
    let mut message = Text::default();
    message.push_str(before);
    message.push_py(middle)?;
    message.push_str(after);
    Ok(PyValueError::new_err(message.to_py(middle.py())?.unbind()))
}
