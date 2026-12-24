//! Python programs with several interpreters.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

/// Whether this is the interpreter that loaded the Rust code first. Its objects must not get into another one.
#[pyfunction]
pub fn is_home(py: Python<'_>) -> PyResult<bool> {
    static HOME: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let modules = py.import("sys")?.getattr("modules")?;
    let home = HOME.get_or_init(py, || modules.clone().unbind());
    Ok(home.is(&modules))
}
