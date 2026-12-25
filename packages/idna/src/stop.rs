//! Why the Rust code does not finish a call.

use pyo3::prelude::*;

/// The end of a call that gives no result.
#[derive(Debug)]
pub enum Stop {
    /// The original code has to do the work, also to report what is wrong.
    NotMine,
    /// Something was raised that must reach the program, such as `KeyboardInterrupt`.
    Raised(PyErr),
}

/// A result, or the reason why there is none.
pub type Found<T> = Result<T, Stop>;

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Raised(error)
    }
}

/// Turns "not mine" into `None`.
pub fn answer<T>(found: Found<T>) -> PyResult<Option<T>> {
    match found {
        Ok(value) => Ok(Some(value)),
        Err(Stop::NotMine) => Ok(None),
        Err(Stop::Raised(error)) => Err(error),
    }
}

/// Goes on only if `condition` is true.
pub fn ensure(condition: bool) -> Found<()> {
    if condition {
        Ok(())
    } else {
        Err(Stop::NotMine)
    }
}
