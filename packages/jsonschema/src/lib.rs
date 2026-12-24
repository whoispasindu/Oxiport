//! Rust core of oxiport-jsonschema.

mod check;
mod equality;
mod failures;
mod formats;
mod guard;
mod home;
mod keyword;
mod kinds;
mod library;
mod patterns;
mod rules;
mod scopes;
mod specification;
mod stop;
mod uris;
mod validation;
mod values;
mod walk;

use pyo3::prelude::*;

/// The compiled half of `oxiport_jsonschema`.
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
