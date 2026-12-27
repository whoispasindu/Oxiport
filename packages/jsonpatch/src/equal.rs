//! RFC 6902 JSON value equality for plain JSON objects.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString};

use crate::stop::{Found, Stop, Watch};

/// Maximum container nesting depth handled in Rust.
const MAX_DEPTH: usize = 200;

enum Kind<'py> {
    None,
    Bool(bool),
    Int(Bound<'py, PyInt>),
    Float(Bound<'py, PyFloat>),
    Str(Bound<'py, PyString>),
    List(Bound<'py, PyList>),
    Dict(Bound<'py, PyDict>),
}

impl<'py> Kind<'py> {
    fn of(value: &Bound<'py, PyAny>) -> Found<Self> {
        if value.is_none() {
            Ok(Self::None)
        } else if let Ok(v) = value.cast_exact::<PyBool>() {
            Ok(Self::Bool(v.is_true()))
        } else if let Ok(v) = value.cast_exact::<PyString>() {
            Ok(Self::Str(v.clone()))
        } else if let Ok(v) = value.cast_exact::<PyInt>() {
            Ok(Self::Int(v.clone()))
        } else if let Ok(v) = value.cast_exact::<PyFloat>() {
            Ok(Self::Float(v.clone()))
        } else if let Ok(v) = value.cast_exact::<PyList>() {
            Ok(Self::List(v.clone()))
        } else if let Ok(v) = value.cast_exact::<PyDict>() {
            Ok(Self::Dict(v.clone()))
        } else {
            Err(Stop::NotMine)
        }
    }
}

fn equal_lists(
    first: &Bound<'_, PyList>,
    second: &Bound<'_, PyList>,
    depth: usize,
    watch: &mut Watch,
) -> Found<bool> {
    if first.len() != second.len() {
        return Ok(false);
    }
    for (left, right) in first.iter().zip(second.iter()) {
        if !equal_depth(&left, &right, depth, watch)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn equal_dicts(
    first: &Bound<'_, PyDict>,
    second: &Bound<'_, PyDict>,
    depth: usize,
    watch: &mut Watch,
) -> Found<bool> {
    if first.len() != second.len() {
        return Ok(false);
    }
    for (key, _) in second.iter() {
        if !key.is_exact_instance_of::<PyString>() {
            return Err(Stop::NotMine);
        }
    }
    for (key, left) in first.iter() {
        if !key.is_exact_instance_of::<PyString>() {
            return Err(Stop::NotMine);
        }
        let Some(right) = second.get_item(&key)? else {
            return Ok(false);
        };
        if !equal_depth(&left, &right, depth, watch)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn equal_depth(
    first: &Bound<'_, PyAny>,
    second: &Bound<'_, PyAny>,
    depth: usize,
    watch: &mut Watch,
) -> Found<bool> {
    watch.step()?;
    if depth > MAX_DEPTH {
        return Err(Stop::NotMine);
    }
    match (Kind::of(first)?, Kind::of(second)?) {
        (Kind::None, Kind::None) => Ok(true),
        (Kind::Bool(a), Kind::Bool(b)) => Ok(a == b),
        (Kind::Str(a), Kind::Str(b)) => Ok(a.as_any().is(b.as_any()) || a.as_any().eq(b.as_any())?),
        (Kind::Int(a), Kind::Int(b)) => Ok(a.as_any().is(b.as_any()) || a.as_any().eq(b.as_any())?),
        (Kind::Float(a), Kind::Float(b)) => {
            let (av, bv) = (a.value(), b.value());
            Ok((av.is_nan() && bv.is_nan()) || av == bv)
        }
        (Kind::Int(a), Kind::Float(b)) => Ok(a.as_any().eq(b.as_any())?),
        (Kind::Float(a), Kind::Int(b)) => Ok(a.as_any().eq(b.as_any())?),
        (Kind::List(a), Kind::List(b)) => equal_lists(&a, &b, depth + 1, watch),
        (Kind::Dict(a), Kind::Dict(b)) => equal_dicts(&a, &b, depth + 1, watch),
        _ => Ok(false),
    }
}

/// Compares two plain JSON values like `_json_equal`.
pub fn equal(
    first: &Bound<'_, PyAny>,
    second: &Bound<'_, PyAny>,
    watch: &mut Watch,
) -> Found<bool> {
    equal_depth(first, second, 0, watch)
}
