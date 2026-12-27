//! Rust core of oxiport-openpyxl.

mod bounds;
mod home;
mod read;
mod stop;
mod types;
mod write;

use pyo3::prelude::*;

/// The compiled half of `oxiport_openpyxl`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::bounds::bounds;
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::read::{SheetReader, StringReader};
    #[pymodule_export]
    use crate::types::Types;
    #[pymodule_export]
    use crate::write::RowWriter;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
