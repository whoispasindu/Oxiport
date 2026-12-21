//! One nesting budget per thread, so that hooks calling back into Rust cannot exhaust the stack.

use std::cell::Cell;

/// How many levels a thread may use. One call may nest values `LIMIT - CALL` deep.
pub const LIMIT: usize = 210;
/// What a call from Python uses.
pub const CALL: usize = 10;
/// What an array or an object uses.
pub const CONTAINER: usize = 1;

thread_local! {
    static USED: Cell<usize> = const { Cell::new(0) };
}

/// Levels in use, given back when dropped.
pub struct Levels(usize);

impl Drop for Levels {
    fn drop(&mut self) {
        USED.set(used().saturating_sub(self.0));
    }
}

/// The number of levels this thread uses.
pub fn used() -> usize {
    USED.get()
}

/// Use some levels, or return None if too few are left.
pub fn enter(levels: usize) -> Option<Levels> {
    let total = used() + levels;
    (total <= LIMIT).then(|| {
        USED.set(total);
        Levels(levels)
    })
}
