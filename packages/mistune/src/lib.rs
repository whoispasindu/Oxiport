//! Rust core of oxiport-mistune.

mod blocks;
mod chars;
mod convert;
mod env;
mod home;
mod hooks;
mod html_tag;
mod inline;
mod interrupt;
mod links;
mod objects;
mod plan;
mod render;
mod run;
mod shared;
mod text;
mod token;
mod url;

use pyo3::prelude::*;

/// The compiled half of `oxiport_mistune`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::plan::Plan;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))?;
        module.add("NAMES", crate::token::NAMES.to_vec())
    }
}
