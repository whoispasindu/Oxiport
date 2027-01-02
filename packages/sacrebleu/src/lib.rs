//! Rust core of oxiport-sacrebleu.

mod bleu;
mod chrf;
mod guard;
mod guards;
mod home;
mod input;
mod library;
mod ngrams;
mod options;
mod prepared;
mod score;
mod space;
mod stop;
mod ter;
mod tokenize;

use pyo3::prelude::*;

/// The compiled half of `oxiport_sacrebleu`.
#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::library::Library;
    #[pymodule_export]
    use crate::prepared::Prepared;

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
