//! Regular expressions that match exactly like Python's `re` module.
//!
//! Patterns with rare features are refused, so that `re` itself can run them.

mod bytes;
mod code;
mod first;
mod node;
mod parse;
mod run;
mod set;

pub use bytes::{Dispatch, FirstBytes};
pub use code::Program;
pub use node::Pattern;
pub use run::{Memory, NoAnswer};
