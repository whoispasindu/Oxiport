//! Counts how often this code runs inside a Python function that it called itself.

use std::cell::Cell;

/// Deeper calls stay in Python, which has a limit for them. The stack of the thread has none.
const DEEPEST: usize = 16;

thread_local! {
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// Exists while a Python function runs.
pub struct Nested;

impl Nested {
    pub fn enter() -> Self {
        DEPTH.set(DEPTH.get() + 1);
        Self
    }

    pub fn is_deep() -> bool {
        DEPTH.get() >= DEEPEST
    }
}

impl Drop for Nested {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get().saturating_sub(1));
    }
}
