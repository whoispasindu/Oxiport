//! What is known about one stemmer before Python is asked.

use crate::machine::{Machine, Step};

/// One translated stemmer.
pub struct Language {
    /// The name of its Python module inside the package.
    pub module: &'static str,
    /// The translation of its `_stem` method.
    pub run: fn(&mut Machine) -> Step<bool>,
    /// The attributes it keeps on the object, beside those of every stemmer.
    pub variables: &'static [&'static str],
}
