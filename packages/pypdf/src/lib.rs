//! Rust core of oxiport-pypdf.

mod cmap;
mod content;
mod filters;
mod guard;
mod home;
mod library;
mod objects;
mod page;
mod scan;
mod stop;
mod text;

use pyo3::prelude::*;

/// The compiled half of `oxiport_pypdf`.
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
