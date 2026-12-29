//! Rust core of oxiport-python-dateutil.

mod cal;
mod delta;
mod dt;
mod guard;
mod home;
mod iso;
mod parse;
mod rule;
mod stop;

use pyo3::prelude::*;

/// The compiled half of `oxiport_dateutil`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::delta::Deltas;
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::iso::Iso;
    #[pymodule_export]
    use crate::parse::Parsing;
    #[pymodule_export]
    use crate::rule::Rules;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
