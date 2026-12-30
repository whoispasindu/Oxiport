//! Rust core of oxiport-prettytable.

mod csv_body;
mod format;
mod guard;
mod home;
mod hrule;
mod html_body;
mod library;
mod markup;
mod options;
mod render;
mod render_general;
mod render_rows;
mod rows;
mod ruler;
mod stop;
mod text;
mod text_options;
mod types;
mod width;

use pyo3::prelude::*;

/// The compiled half of `oxiport_prettytable`.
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
