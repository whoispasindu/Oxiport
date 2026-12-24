//! Rust core of oxiport-jsbeautifier.

mod beautifier;
mod chars;
mod directives;
mod flags;
mod home;
mod literals;
mod output;
mod run;
mod scanner;
mod settings;
mod stop;
mod strings;
mod tables;
mod templates;
mod token;
mod tokenizer;
mod unescape;
mod words;
mod xml;

use pyo3::prelude::*;

/// The compiled half of `oxiport_jsbeautifier`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::run::beautify;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
