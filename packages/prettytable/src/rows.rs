//! Copies and appends batches of ordinary rows.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PyString, PyTuple};

use crate::options::{self, req};
use crate::stop::{Found, Stop, Watch};
use crate::types::Classes;

/// Validates the batch before appending to the original lists.
pub fn add_rows(
    table: &Bound<'_, PyAny>,
    rows: &Bound<'_, PyAny>,
    divider: &Bound<'_, PyAny>,
    classes: &Classes,
) -> Found<bool> {
    let py = table.py();
    let dict = options::table_dict(table, classes)?;
    let field_names = list_attr(&dict, pyo3::intern!(py, "_field_names"))?;
    if field_names.is_empty() || dict.contains(pyo3::intern!(py, "add_row"))? {
        return Err(Stop::NotMine);
    }
    let table_rows = list_attr(&dict, pyo3::intern!(py, "_rows"))?;
    let dividers = list_attr(&dict, pyo3::intern!(py, "_dividers"))?;
    if rows.is(&table_rows) || rows.is(&dividers) || table_rows.is(&dividers) {
        return Err(Stop::NotMine);
    }
    let width = field_names.len();
    let batch = if let Ok(list) = rows.cast_exact::<PyList>() {
        copy_rows(list.iter(), width, &table_rows, &dividers)?
    } else if let Ok(tuple) = rows.cast_exact::<PyTuple>() {
        copy_rows(tuple.iter(), width, &table_rows, &dividers)?
    } else {
        return Err(Stop::NotMine);
    };
    if batch.is_empty() {
        return Ok(true);
    }
    let last = batch.len() - 1;
    let false_value = PyBool::new(py, false);
    let new_dividers = PyList::new(
        py,
        (0..batch.len()).map(|index| {
            if index == last {
                divider
            } else {
                false_value.as_any()
            }
        }),
    )?;
    let batch = PyList::new(py, batch)?;
    table_rows.call_method1(pyo3::intern!(py, "extend"), (batch,))?;
    dividers.call_method1(pyo3::intern!(py, "extend"), (new_dividers,))?;
    Ok(true)
}

fn list_attr<'py>(
    dict: &Bound<'py, pyo3::types::PyDict>,
    name: &Bound<'py, PyString>,
) -> Found<Bound<'py, PyList>> {
    req(dict, name)?
        .cast_into_exact::<PyList>()
        .map_err(|_| Stop::NotMine)
}

fn copy_rows<'py>(
    iter: impl ExactSizeIterator<Item = Bound<'py, PyAny>>,
    width: usize,
    rows: &Bound<'py, PyList>,
    dividers: &Bound<'py, PyList>,
) -> Found<Vec<Bound<'py, PyList>>> {
    let mut batch = Vec::new();
    batch
        .try_reserve_exact(iter.len())
        .map_err(|_| Stop::NotMine)?;
    let mut watch = Watch::default();
    for row in iter {
        watch.step()?;
        if row.is(rows) || row.is(dividers) {
            return Err(Stop::NotMine);
        }
        let copy = if let Ok(list) = row.cast_exact::<PyList>() {
            check_width(list.len(), width)?;
            list.as_sequence()
                .get_slice(0, list.len())?
                .cast_into_exact::<PyList>()
                .map_err(|_| Stop::NotMine)?
        } else if let Ok(tuple) = row.cast_exact::<PyTuple>() {
            check_width(tuple.len(), width)?;
            tuple.as_sequence().to_list()?
        } else {
            return Err(Stop::NotMine);
        };
        batch.push(copy);
    }
    Ok(batch)
}

fn check_width(len: usize, width: usize) -> Found<()> {
    if len != width {
        return Err(Stop::NotMine);
    }
    Ok(())
}
