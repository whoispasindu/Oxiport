//! The built-in types that the Rust code works with. Everything else is left to Python.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyType};

use crate::stop::{Step, Stop};

/// How deep data may be before Python does the work.
const MAX_DEPTH: usize = 100;

/// What a value is, for values of exactly the built-in types.
pub enum Value<'a, 'py> {
    None,
    Bool(bool),
    Number(&'a Bound<'py, PyAny>),
    Str(&'a Bound<'py, PyString>),
    List(&'a Bound<'py, PyList>),
    Dict(&'a Bound<'py, PyDict>),
    /// `collections.OrderedDict`, which has its own order and equality.
    Ordered(&'a Bound<'py, PyDict>),
    Other,
}

/// Looks at the exact type of a value.
pub fn classify<'a, 'py>(
    value: &'a Bound<'py, PyAny>,
    ordered: &Bound<'py, PyType>,
) -> Value<'a, 'py> {
    if let Ok(text) = value.cast_exact::<PyString>() {
        Value::Str(text)
    } else if let Ok(dict) = value.cast_exact::<PyDict>() {
        Value::Dict(dict)
    } else if let Ok(list) = value.cast_exact::<PyList>() {
        Value::List(list)
    } else if value.is_exact_instance_of::<PyInt>() || value.is_exact_instance_of::<PyFloat>() {
        Value::Number(value)
    } else if value.is_none() {
        Value::None
    } else if let Ok(flag) = value.cast_exact::<PyBool>() {
        Value::Bool(flag.is_true())
    } else if value.get_type().is(ordered) && has_no_attributes(value) {
        value.cast::<PyDict>().map_or(Value::Other, Value::Ordered)
    } else {
        Value::Other
    }
}

/// Whether a program has given an `OrderedDict` no attributes, which can hide its methods.
fn has_no_attributes(value: &Bound<'_, PyAny>) -> bool {
    value
        .getattr(intern!(value.py(), "__dict__"))
        .is_ok_and(|attributes| {
            attributes
                .cast::<PyDict>()
                .is_ok_and(|dict| dict.is_empty())
        })
}

/// What `_is_false` of the original says.
pub fn is_false(value: &Value<'_, '_>) -> Step<bool> {
    Ok(match value {
        Value::None => true,
        Value::Bool(flag) => !flag,
        Value::Number(_) => false,
        Value::Str(text) => text.len()? == 0,
        Value::List(list) => list.is_empty(),
        Value::Dict(dict) | Value::Ordered(dict) => dict.is_empty(),
        Value::Other => return Err(Stop::Decline),
    })
}

fn is_zero_or_one(number: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(number.eq(0)? || number.eq(1)?)
}

/// `_equals` of the original, which keeps 0 and 1 apart from `False` and `True`.
pub fn equals<'py>(
    left: &Bound<'py, PyAny>,
    right: &Bound<'py, PyAny>,
    ordered: &Bound<'py, PyType>,
) -> Step<bool> {
    match (classify(left, ordered), classify(right, ordered)) {
        (Value::Number(number), Value::Bool(_)) | (Value::Bool(_), Value::Number(number))
            if is_zero_or_one(number)? =>
        {
            Ok(false)
        }
        _ => operator_equals(left, right, ordered, 0),
    }
}

/// `left == right`, as long as no code of the program can run.
pub fn operator_equals<'py>(
    left: &Bound<'py, PyAny>,
    right: &Bound<'py, PyAny>,
    ordered: &Bound<'py, PyType>,
    depth: usize,
) -> Step<bool> {
    if depth > MAX_DEPTH {
        return Err(Stop::Decline);
    }
    match (classify(left, ordered), classify(right, ordered)) {
        (Value::Other, _) | (_, Value::Other) => Err(Stop::Decline),
        (Value::Ordered(_), Value::Ordered(_) | Value::Dict(_))
        | (Value::Dict(_), Value::Ordered(_)) => Err(Stop::Decline),
        (Value::List(a), Value::List(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }
            for (x, y) in a.iter().zip(b.iter()) {
                if !same_or_equal(&x, &y, ordered, depth)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Value::Dict(a), Value::Dict(b)) => dicts_equal(a, b, ordered, depth),
        _ => Ok(left.eq(right)?),
    }
}

/// How Python compares the elements of lists, where an object is always equal to itself.
pub fn same_or_equal<'py>(
    left: &Bound<'py, PyAny>,
    right: &Bound<'py, PyAny>,
    ordered: &Bound<'py, PyType>,
    depth: usize,
) -> Step<bool> {
    Ok(left.is(right) || operator_equals(left, right, ordered, depth + 1)?)
}

fn dicts_equal<'py>(
    a: &Bound<'py, PyDict>,
    b: &Bound<'py, PyDict>,
    ordered: &Bound<'py, PyType>,
    depth: usize,
) -> Step<bool> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for key in a.keys() {
        if !key.is_exact_instance_of::<PyString>() {
            return Err(Stop::Decline);
        }
        let (Some(x), Some(y)) = (a.get_item(&key)?, b.get_item(&key)?) else {
            return Ok(false);
        };
        if !same_or_equal(&x, &y, ordered, depth)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether there is nothing but built-in types in a value, so that turning it into text runs no code.
pub fn is_plain<'py>(
    value: &Bound<'py, PyAny>,
    ordered: &Bound<'py, PyType>,
    depth: usize,
    budget: &mut usize,
) -> bool {
    *budget = budget.saturating_sub(1);
    if depth > MAX_DEPTH || *budget == 0 {
        return false;
    }
    match classify(value, ordered) {
        Value::Other => false,
        Value::List(list) => list
            .iter()
            .all(|item| is_plain(&item, ordered, depth + 1, budget)),
        Value::Dict(dict) | Value::Ordered(dict) => {
            let simple = |key: Bound<'py, PyAny>| !matches!(classify(&key, ordered), Value::Other);
            dict.keys().iter().all(simple)
                && dict
                    .values()
                    .iter()
                    .all(|item| is_plain(&item, ordered, depth + 1, budget))
        }
        _ => true,
    }
}
