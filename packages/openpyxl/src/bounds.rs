//! The part of a sheet that has cells.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyTuple};

/// The smallest row and column and the largest row and column among the keys of `cells`.
///
/// Gives nothing if there are no cells or if a key is not a pair of ordinary numbers.
#[pyfunction]
pub fn bounds(cells: &Bound<'_, PyAny>) -> Option<(i64, i64, i64, i64)> {
    let mut found: Option<(i64, i64, i64, i64)> = None;
    for (key, _) in cells.cast_exact::<PyDict>().ok()? {
        let (row, column) = position(&key)?;
        found = Some(
            found.map_or((row, column, row, column), |(top, left, bottom, right)| {
                (
                    top.min(row),
                    left.min(column),
                    bottom.max(row),
                    right.max(column),
                )
            }),
        );
    }
    found
}

fn position(key: &Bound<'_, PyAny>) -> Option<(i64, i64)> {
    let pair = key.cast_exact::<PyTuple>().ok()?;
    if pair.len() != 2 {
        return None;
    }
    Some((
        number(&pair.get_item(0).ok()?)?,
        number(&pair.get_item(1).ok()?)?,
    ))
}

fn number(value: &Bound<'_, PyAny>) -> Option<i64> {
    value.cast_exact::<PyInt>().ok()?.as_any().extract().ok()
}
