//! Ctrl+C in long work.

use std::time::{Duration, Instant};

use pyo3::prelude::*;

/// How many steps there are between two looks at the clock.
const STEPS: usize = 16;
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
