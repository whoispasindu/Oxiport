//! Deep copy for plain JSON values with shared-reference memoization.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString};

use crate::stop::{Found, Stop, Watch};

/// Maximum container nesting depth handled in Rust.
const MAX_DEPTH: usize = 200;

/// Maps original Python object addresses to their copies.
pub type Memo<'py> = HashMap<usize, Bound<'py, PyAny>>;

fn is_scalar(value: &Bound<'_, PyAny>) -> bool {
    value.is_none()
        || value.is_exact_instance_of::<PyString>()
        || value.is_exact_instance_of::<PyInt>()
        || value.is_exact_instance_of::<PyBool>()
        || value.is_exact_instance_of::<PyFloat>()
}

fn copy_dict<'py>(
    dict: &Bound<'py, PyDict>,
    key: usize,
    memo: &mut Memo<'py>,
    depth: usize,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let copied = PyDict::new(dict.py());
    memo.insert(key, copied.clone().into_any());
    for (entry_key, entry_value) in dict.iter() {
        if !entry_key.is_exact_instance_of::<PyString>() {
            return Err(Stop::NotMine);
        }
        let cloned = copy_depth(&entry_value, memo, depth + 1, watch)?;
        copied.set_item(entry_key, cloned)?;
    }
    Ok(copied.into_any())
}

fn copy_list<'py>(
    list: &Bound<'py, PyList>,
    key: usize,
    memo: &mut Memo<'py>,
    depth: usize,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let copied = PyList::empty(list.py());
    memo.insert(key, copied.clone().into_any());
    for item in list.iter() {
        let cloned = copy_depth(&item, memo, depth + 1, watch)?;
        copied.append(cloned)?;
    }
    Ok(copied.into_any())
}

fn copy_depth<'py>(
    value: &Bound<'py, PyAny>,
    memo: &mut Memo<'py>,
    depth: usize,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    watch.step()?;
    if depth > MAX_DEPTH {
        return Err(Stop::NotMine);
    }
    if is_scalar(value) {
        return Ok(value.clone());
    }
    let key = value.as_ptr() as usize;
    if let Some(existing) = memo.get(&key) {
        return Ok(existing.clone());
    }
    if let Ok(dict) = value.cast_exact::<PyDict>() {
        return copy_dict(dict, key, memo, depth, watch);
    }
    if let Ok(list) = value.cast_exact::<PyList>() {
        return copy_list(list, key, memo, depth, watch);
    }
    Err(Stop::NotMine)
}

/// Deeply copies a plain JSON value, recording container copies in `memo`.
pub fn copy<'py>(
    value: &Bound<'py, PyAny>,
    memo: &mut Memo<'py>,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    copy_depth(value, memo, 0, watch)
}
