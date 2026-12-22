//! Rust core of `oxiport-tabulate`.

mod align;
mod ansi;
mod cell;
mod column;
mod draw;
mod float;
mod home;
mod input;
mod layout;
mod library;
mod line;
mod multiline;
mod nesting;
mod number;
mod options;
mod original;
mod prepare;
mod row;
mod stop;
mod table;
mod text;
mod value;
mod width;
mod wrap;

use pyo3::prelude::*;

/// The compiled half of `oxiport_tabulate`.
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
