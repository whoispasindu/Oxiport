//! Rust core of oxiport-tldextract.

mod home;
mod host;
mod punycode;
mod reader;
mod suffixes;

use pyo3::prelude::*;

/// The compiled half of `oxiport_tldextract`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::reader::Reader;
    #[pymodule_export]
    use crate::suffixes::{Suffixes, suffixes};

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
