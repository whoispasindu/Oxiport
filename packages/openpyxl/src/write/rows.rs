//! Streaming iterator over all rows of a normal worksheet.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyInt, PyList, PyTuple};

use crate::stop::{Found, Stop};
use crate::write::{RowWriter, cell, xml};

/// Target byte buffer size before yielding finished XML rows to Python.
const CHUNK_SIZE: usize = 256 * 1024;

type CellEntry = (i64, i64, Py<PyAny>);

/// Iterator yielding `bytes` chunks of finished rows and `(row, [cells])` for declined rows.
#[pyclass(module = "oxiport_openpyxl._core")]
pub struct RowIter {
    writer: Option<Py<RowWriter>>,
    row_dimensions: Option<Py<PyAny>>,
    entries: Vec<CellEntry>,
    entry_idx: usize,
    dim_rows: Vec<i64>,
    dim_idx: usize,
    pending: Option<(i64, Py<PyList>)>,
    buf: Vec<u8>,
}

#[pymethods]
impl RowIter {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        if let Some((row_idx, list)) = self.pending.take() {
            return Ok(Some((row_idx, list).into_pyobject(py)?.into_any().unbind()));
        }
        let (Some(writer_py), Some(dims_py)) = (self.writer.as_ref(), self.row_dimensions.as_ref())
        else {
            return Ok(None);
        };
        let mut writer = writer_py.bind(py).try_borrow_mut()?;
        let dims = dims_py.bind(py);
        self.buf.clear();
        while self.buf.len() < CHUNK_SIZE {
            writer.watch_step()?;
            let Some((row_idx, start, end)) = next_row(
                &self.entries,
                &mut self.entry_idx,
                &self.dim_rows,
                &mut self.dim_idx,
            ) else {
                break;
            };
            let slice = self.entries.get(start..end).unwrap_or(&[]);
            let mark = self.buf.len();
            match write_row_entries(py, &mut writer, dims, row_idx, slice, &mut self.buf) {
                Ok(()) => {}
                Err(Stop::Raised(err)) => {
                    self.buf.truncate(mark);
                    return Err(err);
                }
                Err(Stop::NotMine) => {
                    self.buf.truncate(mark);
                    let list = PyList::new(py, slice.iter().map(|(_, _, c)| c.bind(py)))?;
                    if self.buf.is_empty() {
                        return Ok(Some((row_idx, list).into_pyobject(py)?.into_any().unbind()));
                    }
                    self.pending = Some((row_idx, list.unbind()));
                    return Ok(Some(PyBytes::new(py, &self.buf).into_any().unbind()));
                }
            }
        }
        if !self.buf.is_empty() {
            Ok(Some(PyBytes::new(py, &self.buf).into_any().unbind()))
        } else {
            self.entries.clear();
            Ok(None)
        }
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(ref obj) = self.writer {
            visit.call(obj)?;
        }
        if let Some(ref obj) = self.row_dimensions {
            visit.call(obj)?;
        }
        if let Some((_, ref list)) = self.pending {
            visit.call(list)?;
        }
        for (_, _, cell) in &self.entries {
            visit.call(cell)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.writer = None;
        self.row_dimensions = None;
        self.entries.clear();
        self.pending = None;
    }
}

/// Builds a `RowIter` for `cells` and `row_dimensions`, or returns `None` if unsupported.
pub fn make_iter(
    py: Python<'_>,
    writer_bound: &Bound<'_, RowWriter>,
    cells: &Bound<'_, PyAny>,
    row_dimensions: &Bound<'_, PyAny>,
) -> PyResult<Option<Py<RowIter>>> {
    let Ok(cells_dict) = cells.cast_exact::<PyDict>() else {
        return Ok(None);
    };
    let Ok(dims_dict) = row_dimensions.cast::<PyDict>() else {
        return Ok(None);
    };
    let (entries, dim_rows) = {
        let mut writer = writer_bound.try_borrow_mut()?;
        let Some(entries) = collect_cells(&mut writer, cells_dict)? else {
            return Ok(None);
        };
        let Some(dim_rows) = collect_dim_rows(&mut writer, dims_dict)? else {
            return Ok(None);
        };
        (entries, dim_rows)
    };
    let iter = RowIter {
        writer: Some(writer_bound.clone().unbind()),
        row_dimensions: Some(row_dimensions.clone().unbind()),
        entries,
        entry_idx: 0,
        dim_rows,
        dim_idx: 0,
        pending: None,
        buf: Vec::new(),
    };
    Ok(Some(Py::new(py, iter)?))
}

fn collect_cells(
    writer: &mut RowWriter,
    cells_dict: &Bound<'_, PyDict>,
) -> PyResult<Option<Vec<CellEntry>>> {
    let mut entries = Vec::with_capacity(cells_dict.len());
    let mut prev: Option<(i64, i64)> = None;
    let mut is_sorted = true;
    let (keys, values) = (cells_dict.keys(), cells_dict.values());
    for (key, cell) in keys.iter().zip(values.iter()) {
        writer.watch_step()?;
        let Ok(tup) = key.cast_exact::<PyTuple>() else {
            return Ok(None);
        };
        if tup.len() != 2 {
            return Ok(None);
        }
        let row_obj = tup.get_item(0)?;
        let col_obj = tup.get_item(1)?;
        let (Ok(row_int), Ok(col_int)) =
            (row_obj.cast_exact::<PyInt>(), col_obj.cast_exact::<PyInt>())
        else {
            return Ok(None);
        };
        let (Ok(row), Ok(col)) = (
            row_int.as_any().extract::<i64>(),
            col_int.as_any().extract::<i64>(),
        ) else {
            return Ok(None);
        };
        if prev.is_some_and(|p| (row, col) < p) {
            is_sorted = false;
        }
        prev = Some((row, col));
        entries.push((row, col, cell.unbind()));
    }
    if !is_sorted {
        entries.sort_unstable_by_key(|&(row, col, _)| (row, col));
    }
    Ok(Some(entries))
}

fn collect_dim_rows(
    writer: &mut RowWriter,
    dims_dict: &Bound<'_, PyDict>,
) -> PyResult<Option<Vec<i64>>> {
    let mut dim_rows = Vec::with_capacity(dims_dict.len());
    let mut prev: Option<i64> = None;
    let mut is_sorted = true;
    for key in dims_dict.keys().iter() {
        writer.watch_step()?;
        let Ok(row_int) = key.cast_exact::<PyInt>() else {
            return Ok(None);
        };
        let Ok(row) = row_int.as_any().extract::<i64>() else {
            return Ok(None);
        };
        if prev.is_some_and(|p| row < p) {
            is_sorted = false;
        }
        prev = Some(row);
        dim_rows.push(row);
    }
    if !is_sorted {
        dim_rows.sort_unstable();
    }
    Ok(Some(dim_rows))
}

fn next_row(
    entries: &[CellEntry],
    entry_idx: &mut usize,
    dim_rows: &[i64],
    dim_idx: &mut usize,
) -> Option<(i64, usize, usize)> {
    let cell_row = entries.get(*entry_idx).map(|e| e.0);
    let dim_row = dim_rows.get(*dim_idx).copied();
    match (cell_row, dim_row) {
        (None, None) => None,
        (None, Some(dr)) => {
            *dim_idx += 1;
            Some((dr, 0, 0))
        }
        (Some(cr), Some(dr)) if dr < cr => {
            *dim_idx += 1;
            Some((dr, 0, 0))
        }
        (Some(cr), opt_dr) => {
            if opt_dr == Some(cr) {
                *dim_idx += 1;
            }
            let start = *entry_idx;
            let mut end = start;
            while entries.get(end).is_some_and(|e| e.0 == cr) {
                end += 1;
            }
            *entry_idx = end;
            Some((cr, start, end))
        }
    }
}

fn write_row_entries(
    py: Python<'_>,
    writer: &mut RowWriter,
    dims: &Bound<'_, PyAny>,
    row_idx: i64,
    slice: &[CellEntry],
    out: &mut Vec<u8>,
) -> Found<()> {
    xml::write_row_open(py, dims, row_idx, out)?;
    for (_, _, cell_py) in slice {
        cell::write_cell(py, writer, cell_py.bind(py), out)?;
    }
    out.extend_from_slice(b"</row>");
    Ok(())
}
