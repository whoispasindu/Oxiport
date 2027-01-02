//! Rust core of oxiport-hpack.

mod decode;
mod encode;
mod encode_table;
mod guard;
mod home;
mod huffman;
mod huffman_decode;
mod integer;
mod library;
mod names;
mod stop;
mod table;

use pyo3::prelude::*;

/// The compiled half of `oxiport_hpack`.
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
