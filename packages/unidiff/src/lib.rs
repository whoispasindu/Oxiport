//! Rust core of oxiport-unidiff.

mod guard;
mod headers;
mod home;
mod hunks;
mod library;
mod objects;
mod parser;
mod read;
mod render;
mod stop;
mod views;

use pyo3::prelude::*;

/// The compiled half of `oxiport_unidiff`.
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
