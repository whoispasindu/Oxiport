//! JSON preprocessing and recursive splitting matching `RecursiveJsonSplitter`.

pub mod read;
pub mod split;

/// Maximum nesting depth before falling back to Python.
pub const MAX_DEPTH: usize = 200;
