//! A short text that is built without asking the system for memory.

use std::fmt::{Error, Write};

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::stop::{Outcome, Stop};

const LONGEST: usize = 240;

/// The text. If it gets too long, reading it leaves the work to Python.
pub struct Line {
    bytes: [u8; LONGEST],
    size: usize,
    is_full: bool,
}

impl Line {
    /// An empty text.
    pub fn new() -> Self {
        Self {
            bytes: [0; LONGEST],
            size: 0,
            is_full: false,
        }
    }

    /// Adds text at the end.
    pub fn push(&mut self, text: &str) {
        let end = self.size + text.len();
        match self.bytes.get_mut(self.size..end) {
            Some(place) => {
                place.copy_from_slice(text.as_bytes());
                self.size = end;
            }
            None => self.is_full = true,
        }
    }

    /// Adds a character at the end.
    pub fn push_char(&mut self, letter: char) {
        self.push(letter.encode_utf8(&mut [0; 4]));
    }

    /// What is written so far.
    pub fn read(&self) -> Outcome<&str> {
        if self.is_full {
            return Err(Stop::LeaveToPython);
        }
        self.bytes
            .get(..self.size)
            .and_then(|bytes| str::from_utf8(bytes).ok())
            .ok_or(Stop::LeaveToPython)
    }

    /// The text as a Python string.
    pub fn finish<'py>(&self, py: Python<'py>) -> Outcome<Bound<'py, PyString>> {
        Ok(PyString::new(py, self.read()?))
    }
}

impl Write for Line {
    fn write_str(&mut self, text: &str) -> Result<(), Error> {
        self.push(text);
        if self.is_full { Err(Error) } else { Ok(()) }
    }
}
