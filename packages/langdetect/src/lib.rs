//! Rust core of oxiport-langdetect.

mod builder;
mod cleaning;
mod detection;
mod grams;
mod home;
mod letters;
mod model;
mod points;
mod profile;
mod sampling;
mod tables;
mod twister;

use pyo3::prelude::*;

/// The compiled half of `oxiport_langdetect`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::builder::Builder;
    #[pymodule_export]
    use crate::cleaning::append;
    #[pymodule_export]
    use crate::detection::detect;
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::model::Model;
    #[pymodule_export]
    use crate::tables::Tables;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
