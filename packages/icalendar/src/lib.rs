//! Rust core of `oxiport-icalendar`.

mod home;
pub mod line;
pub mod moment;
mod output;
mod params;
mod reader;
mod rule;
mod state;
pub mod text;
mod values;
mod writer;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList, PySet, PyString, PyType};

#[pyfunction]
fn prepare(replaced: &Bound<'_, PySet>) -> PyResult<()> {
    state::prepare(replaced)
}

#[pyfunction]
fn read(parser: &Bound<'_, PyAny>) -> PyResult<()> {
    reader::read(parser)
}

#[pyfunction]
fn write(component: &Bound<'_, PyAny>, sorted: bool) -> PyResult<Option<Py<PyBytes>>> {
    writer::write(component, sorted)
}

#[pyfunction]
fn split_lines(
    py: Python<'_>,
    text: &Bound<'_, PyAny>,
    content_line: &Bound<'_, PyType>,
) -> PyResult<Option<Py<PyList>>> {
    let Some(state) = state::get(py) else {
        return Ok(None);
    };
    if !content_line.is(state.types.content_line.bind(py)) || !text.is_instance_of::<PyString>() {
        return Ok(None);
    }
    let Ok(s) = text.cast::<PyString>()?.to_cow() else {
        return Ok(None);
    };
    let out = PyList::empty(py);
    let strict_attr = intern!(py, "strict");
    for line in text::lines(&s) {
        let item = state.str_new(py, &state.types.content_line, &line)?;
        item.setattr(strict_attr, false)?;
        out.append(item)?;
    }
    Ok(Some(out.unbind()))
}

#[pyfunction]
fn fold_line(py: Python<'_>, line: &Bound<'_, PyAny>) -> PyResult<Option<Py<PyString>>> {
    if !line.is_instance_of::<PyString>() {
        return Ok(None);
    }
    let Ok(s) = line.cast::<PyString>()?.to_cow() else {
        return Ok(None);
    };
    if s.contains('\n') {
        return Ok(None);
    }
    let mut out = String::with_capacity(s.len() + s.len() / 32);
    text::fold_into(&s, &mut out);
    Ok(Some(PyString::new(py, &out).unbind()))
}

#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use super::home::is_home;
    #[pymodule_export]
    use super::{fold_line, prepare, read, split_lines, write};

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
