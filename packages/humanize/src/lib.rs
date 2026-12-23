//! Rust core of oxiport-humanize.

mod bytes;
mod calendar;
mod commas;
mod counting;
mod fixed;
mod fraction;
mod home;
mod input;
mod line;
mod logs;
mod moment;
mod parts;
mod phrase;
mod science;
mod span;
mod state;
mod stop;
mod tongue;

use pyo3::prelude::*;

/// The compiled half of `oxiport_humanize`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::state::Humanizer;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
