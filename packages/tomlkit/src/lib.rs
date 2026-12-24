//! Rust core of oxiport-tomlkit.

mod build;
mod home;
mod library;
mod live;
mod parse;
mod stop;
mod tree;
mod unwrap;
mod write;

use pyo3::prelude::*;

/// The compiled half of `oxiport_tomlkit`.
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
