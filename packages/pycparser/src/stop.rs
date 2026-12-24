//! Why the work can end before it is done.

use std::time::{Duration, Instant};

use pyo3::exceptions::PyException;
use pyo3::prelude::*;

/// How many steps there are between two looks at the clock.
const STEPS: usize = 256;
/// How long Ctrl+C may have to wait.
const PAUSE: Duration = Duration::from_millis(50);

/// The original code has to do it, or there is an error such as Ctrl+C.
#[derive(Debug)]
pub enum Stop {
    NotMine,
    Raised(PyErr),
}

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Raised(error)
    }
}

/// A result, or why there is none.
pub type Found<T> = Result<T, Stop>;

/// What Python gets: nothing if the original code has to do it.
pub fn finish<T>(result: Found<T>) -> PyResult<Option<T>> {
    match result {
        Ok(made) => Ok(Some(made)),
        Err(Stop::NotMine) => Ok(None),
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
    /// Has to be called often. Gives an error if the work has to stop.
    pub fn step(&mut self) -> PyResult<()> {
        self.steps += 1;
        if !self.steps.is_multiple_of(STEPS) {
            return Ok(());
        }
        let now = Instant::now();
        if now.duration_since(*self.last.get_or_insert(now)) < PAUSE {
            return Ok(());
        }
        self.last = Some(now);
        Python::attach(|py| py.check_signals())
    }
}

/// Lets the original code find an error again, which then has its own words. Ctrl+C is not such an error.
pub fn or_leave<T>(result: PyResult<T>) -> Found<T> {
    result.map_err(
        |error| match Python::attach(|py| error.is_instance_of::<PyException>(py)) {
            true => Stop::NotMine,
            false => Stop::Raised(error),
        },
    )
}
