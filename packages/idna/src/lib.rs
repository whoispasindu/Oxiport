//! Rust core of oxiport-idna.

mod bidi;
mod context;
mod data;
mod domain;
mod guard;
mod home;
mod label;
mod library;
mod punycode;
mod remap;
mod stop;
mod unicode;
mod unicode_tables;
mod work;

use pyo3::prelude::*;

/// The compiled half of `oxiport_idna`.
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
