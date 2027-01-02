//! Rust core of oxiport-striprtf.

mod fonts;
mod guard;
mod home;
mod library;
mod output;
mod pictures;
mod scan;
mod state;
mod stop;
mod tables;

use pyo3::prelude::*;

/// The compiled half of `oxiport_striprtf`.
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
