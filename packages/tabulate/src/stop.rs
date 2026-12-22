//! Why drawing a table ended early.

use pyo3::PyErr;

/// The reason to stop drawing.
pub enum Stop {
    /// Python code called from here raised an exception.
    Raised(PyErr),
    /// The original Python code has to read this data first.
    NeedsRows,
    /// Only the original Python code handles this input.
    LeaveToPython,
}

impl Stop {
    /// Data that Rust cannot read may still be fine after Python has read it.
    pub fn before_reading(self) -> Self {
        match self {
            Self::LeaveToPython => Self::NeedsRows,
            other => other,
        }
    }
}

/// A result that can also be left to the original code.
pub type Outcome<T> = Result<T, Stop>;

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Raised(error)
    }
}
