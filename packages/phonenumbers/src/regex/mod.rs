//! A small regular expression engine that follows Python's `re` for the patterns of phone numbers.
//!
//! It knows sets, groups, alternatives, greedy repeats and `$`. Patterns with anything else are declined.

mod compile;
mod parse;
mod run;
mod set;
mod template;

pub use compile::Regex;
pub use run::Groups;
pub use template::{Template, substitute};
