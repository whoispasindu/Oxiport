//! Parsing, rendering and layout for oxiport-pdfminer-six.
mod arcfour;
mod cmap;
mod guard;
mod home;
mod layout;
mod library;
mod objects;
mod render;
mod stop;
mod tokens;
mod xref;

use pyo3::prelude::*;

#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::arcfour::{arcfour, schedule_key};
    #[pymodule_export]
    use crate::cmap::mappings;
    #[pymodule_export]
    use crate::guard::Guard;
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::library::{analyze, render, text};
    #[pymodule_export]
    use crate::xref::offsets;

    #[pymodule_export]
    use crate::tokens::content::operations;
    #[pymodule_export]
    use crate::tokens::objects;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
