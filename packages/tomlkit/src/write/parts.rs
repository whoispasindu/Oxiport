//! The text of a document, as the pieces that its objects have.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyString};

use crate::stop::Stop;

/// Python strings that will be joined at the end, which also works for text that Rust can not read.
pub struct Parts<'py> {
    py: Python<'py>,
    pieces: Vec<Bound<'py, PyString>>,
}

impl<'py> Parts<'py> {
    pub fn new(py: Python<'py>) -> Self {
        Self {
            py,
            pieces: Vec::new(),
        }
    }

    pub fn push(&mut self, piece: &Bound<'py, PyString>) {
        self.pieces.push(piece.clone());
    }

    pub fn extend(&mut self, pieces: &[Bound<'py, PyString>]) {
        self.pieces.extend_from_slice(pieces);
    }

    /// Takes back everything from a piece on.
    pub fn forget(&mut self, start: usize) {
        self.pieces.truncate(start);
    }

    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    /// Whether the text from a piece on needs a line break before a table.
    pub fn is_open(&self, start: usize) -> Result<bool, Stop> {
        for piece in self.pieces.get(start..).unwrap_or_default().iter().rev() {
            let piece = piece.to_cow().map_err(|_| Stop::NotMine)?;
            if let Some(last) = piece.trim_end_matches(' ').chars().next_back() {
                return Ok(last != '\n');
            }
        }
        Ok(false)
    }

    pub fn join(self) -> PyResult<Bound<'py, PyAny>> {
        let pieces = PyList::new(self.py, self.pieces)?;
        intern!(self.py, "").call_method1(intern!(self.py, "join"), (pieces,))
    }
}

/// Whether a string has a line break in it.
pub fn has_break(text: &Bound<'_, PyString>) -> Result<bool, Stop> {
    Ok(text.to_cow().map_err(|_| Stop::NotMine)?.contains('\n'))
}
