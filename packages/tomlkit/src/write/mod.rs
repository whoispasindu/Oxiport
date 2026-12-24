//! Writes TOML, from plain Python values or from the objects of a document.

mod containers;
mod parts;
mod plain;
mod values;

pub use containers::document;
pub use plain::table as plain;

/// How deep things may be inside each other. The original code writes deeper documents.
const MOST_DEEP: usize = 40;
