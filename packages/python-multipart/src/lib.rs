//! Rust core of oxiport-python-multipart.

mod boundary;
mod calls;
mod cells;
mod event;
mod form;
mod guard;
mod header;
mod home;
mod library;
mod machine;
mod options;
mod parser;
mod part_data;
mod parts;
mod query;
mod refs;
mod search;
mod stop;

use pyo3::prelude::*;

/// The compiled half of `oxiport_python_multipart`.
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
