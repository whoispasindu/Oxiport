//! Rust core of oxiport-ftfy.

mod bytes;
mod categories;
mod chars;
mod config;
mod encodings;
mod fixes;
mod functions;
mod garbled;
mod home;
mod pause;
mod pipeline;
mod python;
mod repair;
mod rules;
mod stop;
mod tables;
mod variants;

use pyo3::prelude::*;

/// The compiled half of `oxiport_ftfy`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::functions::{
        badness, decode_inconsistent_utf8, decode_variants, fix_and_explain,
        fix_encoding_and_explain, fix_text, is_bad, unescape_html,
    };
    #[pymodule_export]
    use crate::home::is_home;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
