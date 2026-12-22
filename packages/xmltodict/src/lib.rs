//! Rust core of oxiport-xmltodict.

mod chars;
mod home;
mod read;
mod stop;
mod write;

use pyo3::prelude::*;

/// The compiled half of `oxiport_xmltodict`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::read::parse;
    #[pymodule_export]
    use crate::write::unparse;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
