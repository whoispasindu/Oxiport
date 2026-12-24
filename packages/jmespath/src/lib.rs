//! Rust core of oxiport-jmespath.

mod ast;
mod by;
mod functions;
mod home;
mod interpreter;
mod kind;
mod lexer;
mod parser;
mod stop;
mod tree;

use pyo3::prelude::*;

/// The compiled half of `oxiport_jmespath`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::interpreter::call;
    #[pymodule_export]
    use crate::interpreter::flatten;
    #[pymodule_export]
    use crate::interpreter::project;
    #[pymodule_export]
    use crate::parser::parse;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
