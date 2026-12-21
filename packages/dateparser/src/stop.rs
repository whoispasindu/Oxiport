//! Error and decline signaling for the Rust fast path.

use pyo3::PyErr;

/// Why Rust gave up on a call.
#[derive(Debug)]
pub enum Stop {
    /// Decline and let the original Python code handle the call.
    Decline,
    /// Propagate a Python exception unchanged.
    Raise(PyErr),
}

impl From<PyErr> for Stop {
    fn from(err: PyErr) -> Self {
        Self::Raise(err)
    }
}

/// Result of a step in the Rust fast path.
pub type Step<T> = Result<T, Stop>;

/// Maximum length in characters of date strings handled by Rust.
pub const MAX_TEXT: usize = 400;
