//! Rust core of oxiport-pycparser.

mod build;
mod guard;
mod home;
mod kind;
mod library;
mod parse;
mod scan;
mod scope;
mod stop;
mod tree;
mod write;

use pyo3::prelude::*;

/// The compiled half of `oxiport_pycparser`.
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
