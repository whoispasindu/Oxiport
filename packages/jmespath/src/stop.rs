//! Why the Rust code gives up.

use std::time::{Duration, Instant};

use pyo3::exceptions::{PyOverflowError, PyRecursionError, PyTypeError, PyValueError};
use pyo3::prelude::*;

/// Either the Python code has to do the work, or an error has to reach the caller.
#[derive(Debug)]
pub enum Stop {
    /// Not an ordinary case. The Python code does it again and raises what the original raises.
    Decline,
    /// Ctrl+C and other errors that must not be lost.
    Raise(PyErr),
}

/// The result of a step that can give up.
pub type Step<T> = Result<T, Stop>;

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        let ordinary = Python::attach(|py| {
            error.is_instance_of::<PyTypeError>(py)
                || error.is_instance_of::<PyValueError>(py)
                || error.is_instance_of::<PyOverflowError>(py)
                || error.is_instance_of::<PyRecursionError>(py)
        });
        if ordinary {
            Self::Decline
        } else {
            Self::Raise(error)
        }
    }
}

/// How many steps there are between two looks at the clock.
const STEPS: usize = 64;
/// How long Ctrl+C may have to wait.
const PAUSE: Duration = Duration::from_millis(50);

/// Looks for Ctrl+C from time to time.
#[derive(Debug, Default)]
pub struct Watch {
    steps: usize,
    last: Option<Instant>,
}

impl Watch {
    /// Has to be called often. Gives an error if the work has to stop.
    pub fn step(&mut self, py: Python<'_>) -> Step<()> {
        self.steps += 1;
        if !self.steps.is_multiple_of(STEPS) {
            return Ok(());
        }
        let now = Instant::now();
        if now.duration_since(*self.last.get_or_insert(now)) < PAUSE {
            return Ok(());
        }
        self.last = Some(now);
        py.check_signals().map_err(Stop::Raise)
    }
}
