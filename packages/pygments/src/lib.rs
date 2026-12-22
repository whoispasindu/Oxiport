//! Rust core of `oxiport-pygments`.

mod format;
mod home;
mod kind;
mod lex;
mod position;
mod regex;

use pyo3::prelude::*;

/// The compiled half of `oxiport_pygments`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::format::{Breaks, HtmlLines, write_terminal};
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::lex::{Rule, Table, Tokens, context_tokens, json_tokens, prepare, tokens};

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
