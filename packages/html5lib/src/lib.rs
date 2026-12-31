//! Rust core of oxiport-html5lib.

mod adjust;
mod entities;
mod guard;
mod home;
mod input;
mod later;
mod library;
mod mode;
mod names;
mod output;
mod parser;
mod phases;
mod python;
mod python_stream;
mod quirks;
mod saved;
mod stop;
mod tag;
mod token;
mod tokenizer;
mod tree;
mod watch;
mod wrappers;

use pyo3::prelude::*;

/// The compiled half of `oxiport_html5lib`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::library::Library;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
