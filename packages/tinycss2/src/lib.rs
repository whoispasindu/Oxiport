//! Rust core of oxiport-tinycss2.

mod build;
mod group;
mod guard;
mod home;
mod library;
mod nodes;
mod scan;
mod stop;
mod write;

use pyo3::prelude::*;

/// The compiled half of `oxiport_tinycss2`.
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
