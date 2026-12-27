//! Rust core of oxiport-langchain-text-splitters.

mod copy;
mod guard;
mod home;
mod json;
mod length;
mod library;
mod markdown;
mod merge;
mod owner;
mod pattern;
mod pieces;
mod space;
mod split;
mod stop;
mod text;

use pyo3::prelude::*;

/// The compiled half of `oxiport_langchain_text_splitters`.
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
