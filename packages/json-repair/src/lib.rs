//! Rust core of oxiport-json-repair.

mod array;
mod body;
mod chars;
mod comma;
mod comment;
mod convert;
mod cursor;
mod draft;
mod empty;
mod escape;
mod fence;
mod float;
mod group;
mod home;
mod members;
mod number;
mod object;
mod quote;
mod repair;
mod rows;
mod stop;
mod strict;
mod string;
mod text;
mod top;
mod value;
mod write;

use pyo3::prelude::*;

/// The compiled half of `oxiport_json_repair`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::repair::Repairer;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
