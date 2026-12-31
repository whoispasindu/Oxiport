//! Recognizes objects that leave the tree as it is, such as most records after the first.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString};

use crate::names::Kind;
use crate::shape::depth_limit;
use crate::stop::{Found, Stop};
use crate::tree::{Access, Node, field};

/// Whether adding `obj` would change nothing. This only reads.
pub fn check(
    access: &mut Access<'_>,
    node: &Bound<'_, PyAny>,
    obj: &Bound<'_, PyAny>,
) -> Found<bool> {
    let node = access.node(node, true)?;
    fits(access, &node, obj, 0)
}

fn kind_of(obj: &Bound<'_, PyAny>) -> Option<Kind> {
    if obj.is_exact_instance_of::<PyString>() {
        Some(Kind::String)
    } else if obj.is_exact_instance_of::<PyInt>() || obj.is_exact_instance_of::<PyFloat>() {
        Some(Kind::Number)
    } else if obj.is_exact_instance_of::<PyDict>() {
        Some(Kind::Object)
    } else if obj.is_exact_instance_of::<PyList>() {
        Some(Kind::List)
    } else if obj.is_none() {
        Some(Kind::Null)
    } else if obj.is_exact_instance_of::<PyBool>() {
        Some(Kind::Boolean)
    } else {
        None
    }
}

fn fits(
    access: &mut Access<'_>,
    node: &Node<'_>,
    obj: &Bound<'_, PyAny>,
    depth: usize,
) -> Found<bool> {
    depth_limit(depth)?;
    access.watch.step()?;
    let kind = kind_of(obj).ok_or(Stop::NotMine)?;
    let Some(strategy) = node.strategies().find(|strategy| strategy.kind == kind) else {
        return Ok(false);
    };
    match kind {
        Kind::Number => {
            let py = obj.py();
            Ok(obj.is_exact_instance_of::<PyInt>()
                || field(&strategy.fields, pyo3::intern!(py, "_type"))?
                    .is(pyo3::intern!(py, "number")))
        }
        Kind::List => list(access, &strategy.fields, obj, depth),
        Kind::Object => object(access, &strategy.fields, obj, depth),
        _ => Ok(true),
    }
}

fn list(
    access: &mut Access<'_>,
    fields: &Bound<'_, PyDict>,
    obj: &Bound<'_, PyAny>,
    depth: usize,
) -> Found<bool> {
    let items = field(fields, pyo3::intern!(fields.py(), "_items"))?;
    let node = access.node(&items, true)?;
    for item in obj
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?
        .iter()
    {
        if !fits(access, &node, &item, depth + 1)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn object(
    access: &mut Access<'_>,
    fields: &Bound<'_, PyDict>,
    obj: &Bound<'_, PyAny>,
    depth: usize,
) -> Found<bool> {
    let maps = access.properties(fields)?;
    let Some(required) = maps.required else {
        return Ok(false);
    };
    if !maps.patterns.is_empty() {
        return Err(Stop::NotMine);
    }
    let mut found = 0;
    for (key, value) in obj.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)? {
        if !key.is_exact_instance_of::<PyString>() {
            return Err(Stop::NotMine);
        }
        let Some(child) = maps.plain.get_item(&key)? else {
            return Ok(false);
        };
        let child = access.node(&child, true)?;
        if !fits(access, &child, &value, depth + 1)? {
            return Ok(false);
        }
        found += usize::from(required.contains(&key)?);
    }
    Ok(found == required.len())
}
