//! `sort_by`, `min_by` and `max_by`, which order an array by what an expression gives for each element.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyInt, PyList, PyRange, PyString};

use crate::interpreter::Interpreter;
use crate::stop::{Step, Stop};
use crate::tree::Node;

type Object<'py> = Bound<'py, PyAny>;

pub fn call<'py>(
    interpreter: &mut Interpreter<'py>,
    name: &str,
    array: &Object<'py>,
    body: &Node<'py>,
) -> Step<Object<'py>> {
    let py = interpreter.py;
    let list = array.cast_exact::<PyList>().map_err(|_| Stop::Decline)?;
    if list.is_empty() {
        let kept = if name == "sort_by" {
            array.clone()
        } else {
            py.None().into_bound(py)
        };
        return Ok(kept);
    }
    let keys = keys(interpreter, list, body, name == "sort_by")?;
    let options = PyDict::new(py);
    options.set_item(
        intern!(py, "key"),
        keys.getattr(intern!(py, "__getitem__"))?,
    )?;
    let positions = PyRange::new(
        py,
        0,
        isize::try_from(keys.len()).map_err(|_| Stop::Decline)?,
    )?;
    let builtin = match name {
        "sort_by" => "sorted",
        "min_by" => "min",
        _ => "max",
    };
    let found =
        py.import(intern!(py, "builtins"))?
            .call_method(builtin, (positions,), Some(&options))?;
    if name != "sort_by" {
        return Ok(list.get_item(found.extract()?)?.into_any());
    }
    let order = found.cast_into::<PyList>().map_err(|_| Stop::Decline)?;
    let sorted = order
        .iter()
        .map(|position| Ok(list.get_item(position.extract()?)?))
        .collect::<Step<Vec<_>>>()?;
    interpreter.list(sorted)
}

/// The keys, which all have to be numbers or strings. For `sort_by` they are all the same of the two.
fn keys<'py>(
    interpreter: &mut Interpreter<'py>,
    list: &Bound<'py, PyList>,
    body: &Node<'py>,
    one_kind: bool,
) -> Step<Bound<'py, PyList>> {
    let mut keys = Vec::new();
    let mut texts = None;
    for element in list {
        interpreter.watch.step(interpreter.py)?;
        let key = interpreter.visit(body, &element)?;
        let is_text = key.is_exact_instance_of::<PyString>();
        let number = key.is_exact_instance_of::<PyInt>() || key.is_exact_instance_of::<PyFloat>();
        if !(is_text || number) || (one_kind && *texts.get_or_insert(is_text) != is_text) {
            return Err(Stop::Decline);
        }
        keys.push(key);
    }
    Ok(PyList::new(interpreter.py, keys)?)
}
