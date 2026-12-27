//! Fast deep copy for plain Python containers and scalars.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString};

use crate::stop::{Found, Stop, Watch};

const MAX_DEPTH: usize = 200;

/// Deep-copies plain dicts, lists, and scalar values, preserving shared references.
pub fn deepcopy<'py>(value: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
    if is_exact_scalar(value) {
        return Ok(value.clone());
    }
    let mut memo = HashMap::new();
    let mut watch = Watch::default();
    copy_value(value, &mut memo, 0, &mut watch)
}

/// Whether `value` is one of the immutable JSON values, and no subclass.
pub fn is_exact_scalar(value: &Bound<'_, PyAny>) -> bool {
    value.is_none()
        || value.cast_exact::<PyString>().is_ok()
        || value.cast_exact::<PyInt>().is_ok()
        || value.cast_exact::<PyBool>().is_ok()
        || value.cast_exact::<PyFloat>().is_ok()
}

fn copy_value<'py>(
    value: &Bound<'py, PyAny>,
    memo: &mut HashMap<usize, Bound<'py, PyAny>>,
    depth: usize,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    if is_exact_scalar(value) {
        return Ok(value.clone());
    }
    let addr = value.as_ptr().addr();
    if let Some(existing) = memo.get(&addr) {
        return Ok(existing.clone());
    }
    if depth > MAX_DEPTH {
        return Err(Stop::NotMine);
    }
    watch.step()?;
    if let Ok(dict) = value.cast_exact::<PyDict>() {
        return copy_dict(dict, addr, memo, depth, watch);
    }
    if let Ok(list) = value.cast_exact::<PyList>() {
        return copy_list(list, addr, memo, depth, watch);
    }
    Err(Stop::NotMine)
}

fn copy_dict<'py>(
    dict: &Bound<'py, PyDict>,
    addr: usize,
    memo: &mut HashMap<usize, Bound<'py, PyAny>>,
    depth: usize,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let out = PyDict::new(dict.py());
    memo.insert(addr, out.clone().into_any());
    for (key, item) in dict.iter() {
        watch.step()?;
        if !is_exact_scalar(&key) {
            return Err(Stop::NotMine);
        }
        let copied = copy_value(&item, memo, depth + 1, watch)?;
        out.set_item(key, copied)?;
    }
    Ok(out.into_any())
}

fn copy_list<'py>(
    list: &Bound<'py, PyList>,
    addr: usize,
    memo: &mut HashMap<usize, Bound<'py, PyAny>>,
    depth: usize,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let out = PyList::empty(list.py());
    memo.insert(addr, out.clone().into_any());
    for item in list.iter() {
        watch.step()?;
        let copied = copy_value(&item, memo, depth + 1, watch)?;
        out.append(copied)?;
    }
    Ok(out.into_any())
}
