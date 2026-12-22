//! Regular pauses during long work.

use pyo3::prelude::*;

/// About a millisecond of work.
const BYTES_BETWEEN: usize = 1 << 18;

/// Counts the bytes worked on, to give signals and other threads their turn from time to time.
#[derive(Default)]
pub struct Pauses {
    since_last: usize,
}

impl Pauses {
    /// Counts more bytes, and tells whether that led to a pause.
    pub fn after(&mut self, py: Python<'_>, bytes: usize) -> PyResult<bool> {
        self.since_last += bytes;
        if self.since_last < BYTES_BETWEEN {
            return Ok(false);
        }
        self.since_last = 0;
        py.check_signals()?;
        py.detach(|| ());
        Ok(true)
    }
}
