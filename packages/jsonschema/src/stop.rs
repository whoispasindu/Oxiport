//! Why the Rust code can not answer.

use std::time::{Duration, Instant};

use pyo3::exceptions::PyException;
use pyo3::prelude::*;

/// How many steps there are between two looks at the clock.
const STEPS: usize = 64;
/// How long Ctrl+C may have to wait.
const PAUSE: Duration = Duration::from_millis(50);

/// The end of the work without an answer.
#[derive(Debug)]
pub enum Stop {
    /// The original code has to find out, and raise the error if there is one.
    Unsure,
    /// Ctrl+C and the like.
    Raised(PyErr),
}

/// An answer, if the Rust code has one.
pub type Found<T = bool> = Result<T, Stop>;

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        if Python::attach(|py| error.is_instance_of::<PyException>(py)) {
            Self::Unsure
        } else {
            Self::Raised(error)
        }
    }
}

/// Turns "the original code has to find out" into nothing.
pub fn known<T>(found: Found<T>) -> PyResult<Option<T>> {
    match found {
        Ok(value) => Ok(Some(value)),
        Err(Stop::Unsure) => Ok(None),
        Err(Stop::Raised(error)) => Err(error),
    }
}

/// Looks for Ctrl+C from time to time.
#[derive(Debug, Default)]
pub struct Watch {
    steps: usize,
    last: Option<Instant>,
}

impl Watch {
    /// Has to be called often.
    pub fn step(&mut self, py: Python<'_>) -> Found<()> {
        self.steps += 1;
        if !self.steps.is_multiple_of(STEPS) {
            return Ok(());
        }
        let now = Instant::now();
        if now.duration_since(*self.last.get_or_insert(now)) >= PAUSE {
            self.last = Some(now);
            py.check_signals()?;
        }
        Ok(())
    }
}
