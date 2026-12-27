//! Splitting JSON dictionaries into bounded chunks matching `RecursiveJsonSplitter._json_split`.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyString};

use crate::json::MAX_DEPTH;
use crate::json::read::{JsonValue, add, read_dict, sub};
use crate::stop::{Found, Stop, Watch};

struct SplitState<'py> {
    chunks: Vec<Bound<'py, PyDict>>,
    last_size: i64,
    max_chunk_size: i64,
    min_chunk_size: i64,
    watch: Watch,
}

fn read_i64(me: &Bound<'_, PyAny>, name: &Bound<'_, PyString>) -> Found<i64> {
    let Ok(obj) = me.getattr(name) else {
        return Err(Stop::NotMine);
    };
    obj.cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<i64>()
        .map_err(|_| Stop::NotMine)
}

/// Implements `RecursiveJsonSplitter._json_split` with default arguments.
pub fn split_json<'py>(
    me: &Bound<'py, PyAny>,
    data: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyList>> {
    let py = me.py();
    let max_chunk_size = read_i64(me, pyo3::intern!(py, "max_chunk_size"))?;
    let min_chunk_size = read_i64(me, pyo3::intern!(py, "min_chunk_size"))?;
    if data.is_none() {
        let out = PyList::empty(py);
        out.append(PyDict::new(py))?;
        return Ok(out);
    }
    let dict = data.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
    let mut watch = Watch::default();
    let root = read_dict(dict, 0, &mut watch)?;
    let mut state = SplitState {
        chunks: vec![PyDict::new(py)],
        last_size: 2,
        max_chunk_size,
        min_chunk_size,
        watch,
    };
    let mut path = Vec::new();
    split_rec(py, &root, &mut path, 0, &mut state)?;
    let out = PyList::empty(py);
    for chunk in state.chunks {
        out.append(chunk)?;
    }
    Ok(out)
}

fn split_rec<'a, 'py>(
    py: Python<'py>,
    node: &'a JsonValue<'py>,
    path: &mut Vec<(&'a Bound<'py, PyString>, i64)>,
    depth: usize,
    state: &mut SplitState<'py>,
) -> Found<()> {
    if depth > MAX_DEPTH {
        return Err(Stop::NotMine);
    }
    state.watch.step()?;
    if let Some(entries) = &node.dict {
        for entry in entries {
            state.watch.step()?;
            path.push((&entry.key, entry.key_size));
            let item_size = add(add(entry.key_size, 4)?, entry.value.size)?;
            let remaining = sub(state.max_chunk_size, state.last_size)?;
            if item_size < remaining {
                set_nested(py, path, &entry.value.obj, entry.value.size, state)?;
            } else {
                if state.last_size >= state.min_chunk_size {
                    state.chunks.push(PyDict::new(py));
                    state.last_size = 2;
                }
                split_rec(py, &entry.value, path, depth + 1, state)?;
            }
            path.pop();
        }
    } else if !path.is_empty() {
        set_nested(py, path, &node.obj, node.size, state)?;
    }
    Ok(())
}

fn set_nested<'py>(
    py: Python<'py>,
    path: &[(&Bound<'py, PyString>, i64)],
    value: &Bound<'py, PyAny>,
    value_size: i64,
    state: &mut SplitState<'py>,
) -> Found<()> {
    let Some(((last_key, last_key_size), parents)) = path.split_last() else {
        return Err(Stop::NotMine);
    };
    let Some(root) = state.chunks.last() else {
        return Err(Stop::NotMine);
    };
    let mut current = root.clone();
    for &(key, key_size) in parents {
        if let Some(existing) = current.get_item(key)? {
            current = existing
                .cast_into_exact::<PyDict>()
                .map_err(|_| Stop::NotMine)?;
        } else {
            let was_empty = current.is_empty();
            let child = PyDict::new(py);
            current.set_item(key, &child)?;
            let delta = add(key_size, if was_empty { 4 } else { 6 })?;
            state.last_size = add(state.last_size, delta)?;
            current = child;
        }
    }
    if current.contains(last_key)? {
        return Err(Stop::NotMine);
    }
    let was_empty = current.is_empty();
    current.set_item(last_key, value)?;
    let delta = add(
        add(*last_key_size, if was_empty { 2 } else { 4 })?,
        value_size,
    )?;
    state.last_size = add(state.last_size, delta)?;
    Ok(())
}
