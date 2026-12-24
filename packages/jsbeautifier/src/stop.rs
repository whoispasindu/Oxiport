//! Why the Rust code gives up, and looking for Ctrl+C from time to time.

use pyo3::prelude::*;

/// Something only the original code does, or an error such as `KeyboardInterrupt`.
#[derive(Debug)]
pub enum Halt {
    Decline,
    Error(PyErr),
}

/// What gives `Halt` instead of a value.
pub type Step<T = ()> = Result<T, Halt>;

/// Python would raise here, so the original code has to run.
pub fn decline<T>() -> Step<T> {
    Err(Halt::Decline)
}

const BETWEEN: usize = 1 << 22;

/// Counts work and runs the signal handlers of Python after enough of it.
#[derive(Debug, Default)]
pub struct Ticks(usize);

impl Ticks {
    pub fn add(&mut self, work: usize) -> Step {
        self.0 += work + 1;
        if self.0 < BETWEEN {
            return Ok(());
        }
        self.0 = 0;
        Python::attach(|py| py.check_signals()).map_err(Halt::Error)
    }
}
