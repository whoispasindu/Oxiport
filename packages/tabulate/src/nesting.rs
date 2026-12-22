//! Tables inside of tables.

use std::cell::Cell;

use crate::stop::{Outcome, Stop};

const MOST: usize = 4;

thread_local! {
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// A table that is being drawn. Its values can draw tables too, and only Python notices when that never ends.
pub struct Nesting(());

impl Nesting {
    /// Begins a table, unless it is too deep inside of others.
    pub fn enter() -> Outcome<Self> {
        let depth = DEPTH.get();
        if depth >= MOST {
            return Err(Stop::LeaveToPython);
        }
        DEPTH.set(depth + 1);
        Ok(Self(()))
    }
}

impl Drop for Nesting {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get().saturating_sub(1));
    }
}
