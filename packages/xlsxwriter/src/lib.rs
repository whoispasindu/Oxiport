//! Rust core of oxiport-xlsxwriter.

mod autofit;
mod cell;
mod date;
mod escape;
mod formula;
mod guard;
mod home;
mod library;
mod name;
mod number;
mod output;
mod sheet;
mod store;
mod strings;
mod style;
mod table;

use pyo3::prelude::*;

/// The compiled half of `oxiport_xlsxwriter`.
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
