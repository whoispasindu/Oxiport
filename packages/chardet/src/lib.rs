//! Rust core of oxiport-chardet.

mod bytes;
mod confusion;
mod corrections;
mod declarations;
mod decode;
mod escape;
mod found;
mod functions;
mod home;
mod host;
mod language;
mod magic;
mod marks;
mod markup;
mod multibyte;
mod pipeline;
mod plain;
mod profile;
mod rank;
mod score;
mod structure;
mod tables;
mod wide;

use pyo3::prelude::*;

/// The compiled half of `oxiport_chardet`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::functions::{detect, rank};
    #[pymodule_export]
    use crate::home::is_home;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
