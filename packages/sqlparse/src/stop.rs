//! Why the Rust code gave up on an input.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

/// The reason for stopping early.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The original Python code has to handle this input.
    Decline,
    /// Groups are nested deeper than this.
    TooDeep(usize),
    /// A group holds more tokens than this.
    TooMany(usize),
}

/// The result of a step that only changes the tree.
pub type Done = Result<(), Stop>;

impl Stop {
    /// Return None for [`Stop::Decline`], or raise `SQLParseError`.
    pub fn into_result<T>(self, py: Python<'_>) -> PyResult<Option<T>> {
        let message = match self {
            Self::Decline => return Ok(None),
            Self::TooDeep(limit) => format!("Maximum grouping depth exceeded ({limit})."),
            Self::TooMany(limit) => format!("Maximum number of tokens exceeded ({limit})."),
        };
        static ERROR: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let class = ERROR.import(py, "oxiport_sqlparse.exceptions", "SQLParseError")?;
        Err(PyErr::from_value(class.call1((message,))?))
    }
}
