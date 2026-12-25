//! One call, which checks no more than what it uses.

use std::cell::Cell;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::data::{Idna, Uts46};
use crate::library::Library;
use crate::stop::Found;
use crate::unicode::Props;

/// The state of one call.
pub struct Work<'a, 'py> {
    pub py: Python<'py>,
    library: &'a Library,
    is_text_checked: Cell<bool>,
}

impl<'a, 'py> Work<'a, 'py> {
    /// Checks what every call needs.
    pub fn new(py: Python<'py>, library: &'a Library) -> Found<Self> {
        library.check_plain(py)?;
        Ok(Self {
            py,
            library,
            is_text_checked: Cell::new(false),
        })
    }

    /// The tables, after checking what work on characters needs.
    pub fn idna(&self) -> Found<&'a Idna> {
        if !self.is_text_checked.get() {
            self.library.check_text(self.py)?;
            self.is_text_checked.set(true);
        }
        self.library.idna(self.py)
    }

    pub fn uts46(&self) -> Found<&'a Uts46> {
        self.idna()?;
        self.library.uts46(self.py)
    }

    pub fn props(&self, character: char) -> Props {
        Props::of(character, self.library.is_known_unicode())
    }

    /// Whether text is in NFC, asking Python only if the table can not tell.
    pub fn is_nfc(&self, text: &str) -> Found<bool> {
        if self.is_surely_nfc(text) {
            return Ok(true);
        }
        let normal = self.normalize(PyString::new(self.py, text).as_any())?;
        Ok(normal.extract::<String>()? == text)
    }

    pub fn is_surely_nfc(&self, text: &str) -> bool {
        let mut last = 0;
        text.chars().all(|character| {
            if character.is_ascii() {
                last = 0;
                return true;
            }
            let props = self.props(character);
            let combining = props.combining();
            let in_order = combining == 0 || last <= combining;
            last = combining;
            in_order && !props.needs_nfc_check()
        })
    }

    pub fn normalize(&self, text: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
        self.library.normalize(text)
    }
}
