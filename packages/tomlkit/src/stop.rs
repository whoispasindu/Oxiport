//! Why the work can end before it is done.

use std::time::{Duration, Instant};

use pyo3::exceptions::{PyAttributeError, PyLookupError, PyTypeError, PyValueError};
use pyo3::prelude::*;

use crate::tree::NotMine;

/// How many steps there are between two looks at the clock.
const STEPS: usize = 64;
/// How long Ctrl+C may have to wait.
const PAUSE: Duration = Duration::from_millis(50);

/// The original code has to do it, or there is an error such as Ctrl+C.
#[derive(Debug)]
pub enum Stop {
    NotMine,
    Raised(PyErr),
}

impl From<NotMine> for Stop {
    fn from(_: NotMine) -> Self {
        Self::NotMine
    }
}

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Raised(error)
    }
}

/// What Python gets: nothing if the original code has to do it.
pub fn finish<T>(result: Result<T, Stop>) -> PyResult<Option<T>> {
    match result {
        Ok(made) => Ok(Some(made)),
        Err(Stop::NotMine) => Ok(None),
        Err(Stop::Raised(error)) => Err(error),
    }
}

/// The same for work on objects that a program may have changed. If one of them does not fit, the original code shows
/// what happens with it. `own` is the class of the library's errors.
pub fn finish_live<T>(own: &Bound<'_, PyAny>, result: Result<T, Stop>) -> PyResult<Option<T>> {
    match finish(result) {
        Err(error) if is_misfit(own, &error) => Ok(None),
        result => result,
    }
}

fn is_misfit(own: &Bound<'_, PyAny>, error: &PyErr) -> bool {
    let py = own.py();
    error.is_instance(py, own)
        || error.is_instance_of::<PyTypeError>(py)
        || error.is_instance_of::<PyValueError>(py)
        || error.is_instance_of::<PyLookupError>(py)
        || error.is_instance_of::<PyAttributeError>(py)
}

/// Looks for Ctrl+C from time to time.
#[derive(Debug, Default)]
pub struct Watch {
    steps: usize,
    last: Option<Instant>,
}

impl Watch {
    /// Has to be called often. Gives an error if the work has to stop.
    pub fn step(&mut self, py: Python<'_>) -> PyResult<()> {
        if self.is_due() {
            py.check_signals()
        } else {
            Ok(())
        }
    }

    /// The same for work that does not hold the lock of the interpreter.
    pub fn step_detached(&mut self) -> PyResult<()> {
        if self.is_due() {
            Python::attach(|py| py.check_signals())
        } else {
            Ok(())
        }
    }

    fn is_due(&mut self) -> bool {
        self.steps += 1;
        if !self.steps.is_multiple_of(STEPS) {
            return false;
        }
        let now = Instant::now();
        if now.duration_since(*self.last.get_or_insert(now)) < PAUSE {
            return false;
        }
        self.last = Some(now);
        true
    }
}
