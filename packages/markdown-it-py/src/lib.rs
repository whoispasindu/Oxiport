//! Rust core of oxiport-markdown-it-py.

mod block;
mod chars;
mod config;
mod core_rules;
mod helpers;
mod home;
mod html_tag;
mod inline;
mod interrupt;
mod objects;
mod pipeline;
mod refs;
mod renderer;
mod smartquotes;
mod token;
mod typography;
mod url;

use pyo3::prelude::*;

/// The compiled half of `oxiport_markdown_it`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::pipeline::parse;
    #[pymodule_export]
    use crate::pipeline::render;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
