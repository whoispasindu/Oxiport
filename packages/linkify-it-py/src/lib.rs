//! Rust core of oxiport-linkify-it-py.

mod build;
mod config;
mod guard;
mod home;
mod instance;
mod library;
mod punct;
mod scan;
mod stop;

use pyo3::prelude::*;

/// The compiled half of `oxiport_linkify_it`.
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
