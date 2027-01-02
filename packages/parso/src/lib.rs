//! Rust core of oxiport-parso.

mod guard;
mod home;
mod library;
mod lines;
mod parse;
mod stop;
mod tokenize;

use pyo3::prelude::*;

/// The compiled half of `oxiport_parso`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::library::Library;

    #[pymodule_export]
    use crate::parse::Compiled;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
