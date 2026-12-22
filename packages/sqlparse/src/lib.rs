//! Rust core of `oxiport-sqlparse`.

mod api;
mod chars;
mod contents;
mod filters;
mod format;
mod group;
mod home;
mod kind;
mod lex;
mod lexicon;
mod objects;
mod options;
mod split;
mod stop;
mod tree;
mod word;

use pyo3::prelude::*;

/// The compiled half of `oxiport_sqlparse`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::api::{format_text, split_text, statements, tokenize};
    #[pymodule_export]
    use crate::contents::Contents;
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::lexicon::Lexicon;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
