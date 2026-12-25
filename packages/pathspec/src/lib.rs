//! Rust core of oxiport-pathspec.

mod glob;
mod guard;
mod home;
mod library;
mod normal;
mod path;
mod program;
mod regex;
mod scan;
mod spec;
mod table;
mod translate;

use pyo3::prelude::*;

/// The compiled half of `oxiport_pathspec`.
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
