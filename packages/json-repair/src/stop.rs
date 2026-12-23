//! Why the Rust code ended early.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// The reason to stop.
#[derive(Debug)]
pub enum Stop {
    /// Strict mode does not accept the text, with this message.
    Refused(&'static str),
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

/// Turns the reason to stop into something Python understands: `None` means that Python has to do the work.
pub fn answer<T>(outcome: Outcome<T>) -> PyResult<Option<T>> {
    match outcome {
        Ok(value) => Ok(Some(value)),
        Err(Stop::LeaveToPython) => Ok(None),
        Err(Stop::Refused(message)) => Err(PyValueError::new_err(message)),
        Err(Stop::Raised(error)) => Err(error),
    }
}
