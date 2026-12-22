//! Rust core of `oxiport-json5`.

mod contents;
mod convert;
mod cursor;
mod depth;
mod document;
mod home;
mod number;
mod quote;
mod read;
mod settings;
mod space;
mod strings;
mod text;
mod unicode;
mod write;

use pyo3::prelude::*;

/// The compiled half of `oxiport_json5`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::contents::Contents;
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::read::parse;
    #[pymodule_export]
    use crate::settings::writer;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
