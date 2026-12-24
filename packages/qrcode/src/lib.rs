//! Rust core of oxiport-qrcode.

mod bits;
mod blank;
mod blocks;
mod canvas;
mod cells;
mod galois;
mod gradient;
mod home;
mod lines;
mod masks;
mod paths;
mod penalty;
mod symbol;
mod terminal;
mod work;

use pyo3::prelude::*;

/// The compiled half of `oxiport_qrcode`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::canvas::{coverage, stamp};
    #[pymodule_export]
    use crate::gradient::tint;
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::paths::subpaths;
    #[pymodule_export]
    use crate::terminal::draw_text;
    #[pymodule_export]
    use crate::work::{fit, make};

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
