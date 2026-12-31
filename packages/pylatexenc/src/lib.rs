//! Rust core of oxiport-pylatexenc.

mod args;
mod build;
mod classes;
mod context;
mod encode;
mod guard;
mod home;
mod letters;
mod library;
mod parse;
mod pyargs;
mod rules;
mod specs;
mod state;
mod stop;
mod text;
mod token;
mod tree;
mod values;
mod walker;

#[pyo3::pymodule]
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
