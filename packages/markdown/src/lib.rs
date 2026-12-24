//! Rust core of oxiport-markdown.

mod blocks;
mod chars;
mod convert;
mod dict;
mod doc;
mod fence;
mod footnotes;
mod home;
mod html;
mod inline;
mod normalize;
mod plan;
mod post;
mod run;
mod serialize;
mod steps;
mod text;
mod tree;

use pyo3::prelude::*;

/// The compiled half of `oxiport_markdown`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::convert::Document;
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::plan::Plan;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
