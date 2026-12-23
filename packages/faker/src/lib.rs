//! Rust core of oxiport-faker.

mod checksum;
mod elements;
mod engine;
mod folders;
mod home;
mod known;
mod lorem;
mod marks;
mod numbers;
mod prose;
mod rng;
mod shapes;
mod slug;
mod tokens;
mod words;

use pyo3::prelude::*;

/// The compiled half of `oxiport_faker`.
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
