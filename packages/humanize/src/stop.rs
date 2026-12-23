//! Why the Rust code ended early.

use pyo3::prelude::*;
use pyo3::types::PyString;

/// The reason to stop.
pub enum Stop {
    /// Python code called from here raised an exception.
    Raised(PyErr),
    /// Only the original Python code handles this input.
    LeaveToPython,
}

/// A result that can also be left to the original code.
pub type Outcome<T> = Result<T, Stop>;

/// What Python gets: the text, or `None` if the original code has to do the work.
pub type Answer<'py> = PyResult<Option<Bound<'py, PyString>>>;

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Raised(error)
    }
}

/// Turns the reason to stop into something Python understands.
pub fn answer(outcome: Outcome<Bound<'_, PyString>>) -> Answer<'_> {
    match outcome {
        Ok(text) => Ok(Some(text)),
        Err(Stop::LeaveToPython) => Ok(None),
        Err(Stop::Raised(error)) => Err(error),
    }
}
