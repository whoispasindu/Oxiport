//! Ctrl+C, and errors in places that can not give them back.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use pyo3::prelude::*;

/// How many steps there are between two looks at the clock.
const STEPS: usize = 16;
/// How long Ctrl+C may have to wait.
const PAUSE: Duration = Duration::from_millis(50);

thread_local! {
    static KEPT: RefCell<Option<PyErr>> = const { RefCell::new(None) };
}

/// Keeps an error until somebody asks for it.
pub fn keep(error: PyErr) {
    KEPT.with_borrow_mut(|kept| {
        kept.get_or_insert(error);
    });
}

/// Gives the error that was kept.
pub fn take() -> Option<PyErr> {
    KEPT.with_borrow_mut(Option::take)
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
        take().map_or_else(|| Python::attach(|py| py.check_signals()), Err)
    }
}
