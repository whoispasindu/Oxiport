//! Converts finalized diff operations into a Python list of operation dicts.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::copy::{self, Memo};
use crate::diff::ops::FinalOp;
use crate::diff::tree::NodeId;
use crate::stop::{Found, Stop, Watch};

fn copy_node<'py>(
    py: Python<'py>,
    objects: &[Py<PyAny>],
    node: NodeId,
    memo: &mut Memo<'py>,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let raw = objects.get(node as usize).ok_or(Stop::NotMine)?.bind(py);
    copy::copy(raw, memo, watch)
}

fn value_op<'py>(
    py: Python<'py>,
    name: &Bound<'py, PyString>,
    path: &str,
    value: Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    dict.set_item(pyo3::intern!(py, "op"), name)?;
    dict.set_item(pyo3::intern!(py, "path"), PyString::new(py, path))?;
    dict.set_item(pyo3::intern!(py, "value"), value)?;
    Ok(dict)
}

fn make_op<'py>(
    py: Python<'py>,
    op: &FinalOp,
    objects: &[Py<PyAny>],
    memo: &mut Memo<'py>,
    watch: &mut Watch,
) -> Found<Bound<'py, PyDict>> {
    match op {
        FinalOp::Add { path, value } => {
            let copied = copy_node(py, objects, *value, memo, watch)?;
            Ok(value_op(py, pyo3::intern!(py, "add"), path, copied)?)
        }
        FinalOp::Remove { path } => {
            let dict = PyDict::new(py);
            dict.set_item(pyo3::intern!(py, "op"), pyo3::intern!(py, "remove"))?;
            dict.set_item(pyo3::intern!(py, "path"), PyString::new(py, path))?;
            Ok(dict)
        }
        FinalOp::Replace { path, value } => {
            let copied = copy_node(py, objects, *value, memo, watch)?;
            Ok(value_op(py, pyo3::intern!(py, "replace"), path, copied)?)
        }
        FinalOp::Move { from, path } => {
            let dict = PyDict::new(py);
            dict.set_item(pyo3::intern!(py, "op"), pyo3::intern!(py, "move"))?;
            dict.set_item(pyo3::intern!(py, "from"), PyString::new(py, from))?;
            dict.set_item(pyo3::intern!(py, "path"), PyString::new(py, path))?;
            Ok(dict)
        }
        FinalOp::Test { path, value } => {
            let copied = copy_node(py, objects, *value, memo, watch)?;
            Ok(value_op(py, pyo3::intern!(py, "test"), path, copied)?)
        }
        FinalOp::Append { path, suffix } => {
            let val = PyString::new(py, suffix).into_any();
            Ok(value_op(py, pyo3::intern!(py, "append"), path, val)?)
        }
    }
}

/// Builds the Python list of operation dicts, sharing one copy memo across all values.
pub fn build<'py>(
    py: Python<'py>,
    ops: &[FinalOp],
    objects: &[Py<PyAny>],
    watch: &mut Watch,
) -> Found<Bound<'py, PyList>> {
    let list = PyList::empty(py);
    let mut memo = Memo::default();
    for op in ops {
        watch.step()?;
        list.append(make_op(py, op, objects, &mut memo, watch)?)?;
    }
    Ok(list)
}
