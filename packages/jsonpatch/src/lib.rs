//! Rust core of oxiport-jsonpatch.

mod apply;
mod copy;
mod diff;
mod equal;
mod guard;
mod home;
mod library;
mod operation;
mod pointer;
mod stop;
mod text;

use pyo3::prelude::*;

/// The compiled half of `oxiport_jsonpatch`.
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
