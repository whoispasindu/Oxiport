//! Why the Rust code ended early.

use pyo3::PyErr;

/// The reason to stop.
pub enum Stop {
    /// Python code called from here raised an exception.
    Raised(PyErr),
    /// Only the original Python code handles this input.
    LeaveToPython,
}

/// A result that can also be left to the original code.
pub type Outcome<T> = Result<T, Stop>;

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Raised(error)
    }
}
