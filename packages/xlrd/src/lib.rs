//! Rust core of oxiport-xlrd.

mod guard;
mod home;
mod library;
mod records;
mod rows;
mod sheet;
mod sst;
mod stop;
mod xf;

use pyo3::prelude::*;

/// The compiled half of `oxiport_xlrd`.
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
