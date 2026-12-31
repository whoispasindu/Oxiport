//! Rust core of oxiport-graphql-core.

mod bindings;
mod build;
mod guard;
mod home;
mod lexer;
mod library;
mod names;
mod parser;
mod printer;
mod stop;
mod strings;
mod strip;
mod token;
mod tree;

use pyo3::prelude::*;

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
