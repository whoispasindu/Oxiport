//! The dictionaries that `ast.py` builds, with the keys in the same order.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

fn with_children<'py>(
    py: Python<'py>,
    kind: &str,
    children: &[Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyDict>> {
    let node = PyDict::new(py);
    node.set_item(intern!(py, "type"), kind)?;
    node.set_item(intern!(py, "children"), PyList::new(py, children)?)?;
    Ok(node)
}

/// A node with a type and children.
pub fn node<'py>(
    py: Python<'py>,
    kind: &str,
    children: &[Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyAny>> {
    Ok(with_children(py, kind, children)?.into_any())
}

/// A node that has its value after the children.
pub fn valued<'py>(
    py: Python<'py>,
    kind: &str,
    children: &[Bound<'py, PyAny>],
    value: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let node = with_children(py, kind, children)?;
    node.set_item(intern!(py, "value"), value)?;
    Ok(node.into_any())
}

/// An index or a literal, which have their value before the children.
pub fn value_first<'py>(
    py: Python<'py>,
    kind: &str,
    value: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let node = PyDict::new(py);
    node.set_item(intern!(py, "type"), kind)?;
    node.set_item(intern!(py, "value"), value)?;
    node.set_item(intern!(py, "children"), PyList::empty(py))?;
    Ok(node.into_any())
}

/// The node for `@` where it is not written.
pub fn identity(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    node(py, "identity", &[])
}
