//! Rust core of oxiport-snowballstemmer.

mod among;
mod engine;
mod grouping;
mod home;
mod job;
mod language;
mod machine;
mod slices;
mod stemmers;
mod watch;
mod words;

use pyo3::prelude::*;

/// The compiled half of `oxiport_snowballstemmer`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::engine::Engine;
    #[pymodule_export]
    use crate::home::is_home;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
