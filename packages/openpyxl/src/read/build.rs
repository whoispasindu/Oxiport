//! Construction of Python rows, cells, read-only tuples, and row dimensions.

use pyo3::exceptions::PyValueError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString, PyTuple};

use crate::types::Types;

use super::build_val::{build_cell_value, cell_has_side_effect};
use super::cell::CellData;
use super::cell_val::DataType;
use super::row::RowData;
use super::value::format_i64;

/// Shared Python handles and row buffers needed during Phase 2 construction.
pub struct BuildCtx<'a, 'py> {
    pub py: Python<'py>,
    pub types: &'a Types,
    pub parser: &'a Bound<'py, PyAny>,
    pub epoch: &'a Bound<'py, PyAny>,
    pub shared_strings: &'a Bound<'py, PyList>,
    pub raw: &'a str,
    pub row: &'a RowData,
    pub scratch: &'a mut String,
}

/// Returns the interned Python string for a cell data type code.
pub fn data_type_py<'py>(py: Python<'py>, dt: DataType) -> &'py Bound<'py, PyString> {
    match dt {
        DataType::N => intern!(py, "n"),
        DataType::S => intern!(py, "s"),
        DataType::B => intern!(py, "b"),
        DataType::Str => intern!(py, "str"),
        DataType::D => intern!(py, "d"),
        DataType::E => intern!(py, "e"),
        DataType::InlineStr => intern!(py, "inlineStr"),
        DataType::F => intern!(py, "f"),
    }
}

/// Records row dimension attributes on `parser.row_dimensions` when required.
pub fn set_row_dimensions(
    py: Python<'_>,
    row_dims: &Bound<'_, PyAny>,
    raw: &str,
    row: &RowData,
) -> PyResult<()> {
    if !row.has_row_dim {
        return Ok(());
    }
    let dict = PyDict::new(py);
    for attr in &row.row_attrs {
        let k = attr.key.resolve(raw, &row.arena).unwrap_or("");
        let v = attr.val.resolve(raw, &row.arena).unwrap_or("");
        dict.set_item(k, v)?;
    }
    let mut num_buf = [0u8; 24];
    let key = format_i64(row.row_index, &mut num_buf);
    row_dims.set_item(key, dict)
}

/// Builds a list of cell dictionaries matching `WorkSheetParser.parse_row`.
pub fn build_dict_row<'py>(ctx: &mut BuildCtx<'_, 'py>) -> PyResult<Bound<'py, PyList>> {
    let py = ctx.py;
    let list = PyList::empty(py);
    for cell in &ctx.row.cells {
        let (val, dt) = build_cell_value(ctx, cell)?;
        let dict = PyDict::new(py);
        dict.set_item(intern!(py, "row"), cell.row)?;
        dict.set_item(intern!(py, "column"), cell.col)?;
        dict.set_item(intern!(py, "value"), val)?;
        dict.set_item(intern!(py, "data_type"), data_type_py(py, dt))?;
        dict.set_item(intern!(py, "style_id"), cell.style_id)?;
        list.append(dict)?;
    }
    Ok(list)
}

/// Ensures every `style_id` in `cells` is in range, is a `StyleArray`, and has cached bytes.
pub fn ensure_styles_cached(
    py: Python<'_>,
    types: &Types,
    cell_styles: &Bound<'_, PyList>,
    cache: &mut Vec<Option<Py<PyBytes>>>,
    cells: &[CellData],
) -> PyResult<bool> {
    let total = cell_styles.len();
    if cache.len() < total {
        cache.resize_with(total, || None);
    }
    let style_cls = types.style_array.bind(py);
    for cell in cells {
        let idx = cell.style_id as usize;
        if idx >= total {
            return Ok(false);
        }
        if cache.get(idx).is_some_and(Option::is_none) {
            let item = cell_styles.get_item(idx)?;
            if !item.is_instance(style_cls)? {
                return Ok(false);
            }
            let raw = item
                .call_method0(intern!(py, "tobytes"))?
                .cast_into::<PyBytes>()?;
            if let Some(slot) = cache.get_mut(idx) {
                *slot = Some(raw.unbind());
            }
        }
    }
    Ok(true)
}

/// Creates `Cell` instances directly and inserts them into `ws._cells`.
pub fn bind_cells_row(
    ctx: &mut BuildCtx<'_, '_>,
    ws: &Bound<'_, PyAny>,
    ws_cells: &Bound<'_, PyDict>,
    style_cache: &[Option<Py<PyBytes>>],
) -> PyResult<()> {
    let py = ctx.py;
    let none = py.None();
    let new_obj = ctx.types.new_object.bind(py);
    let cell_cls = ctx.types.cell.bind(py);
    let new_arr = ctx.types.new_array.bind(py);
    let style_cls = ctx.types.style_array.bind(py);
    let typecode = intern!(py, "i");

    for cell in &ctx.row.cells {
        let (val, dt) = build_cell_value(ctx, cell)?;
        let Some(Some(raw_bytes)) = style_cache.get(cell.style_id as usize) else {
            return Err(PyValueError::new_err("missing cached style"));
        };
        let style = new_arr.call1((style_cls, typecode, raw_bytes.bind(py)))?;
        let obj = new_obj.call1((cell_cls,))?;
        obj.setattr(intern!(py, "parent"), ws)?;
        obj.setattr(intern!(py, "_style"), style)?;
        obj.setattr(intern!(py, "row"), cell.row)?;
        obj.setattr(intern!(py, "column"), cell.col)?;
        obj.setattr(intern!(py, "_value"), val)?;
        obj.setattr(intern!(py, "data_type"), data_type_py(py, dt))?;
        obj.setattr(intern!(py, "_hyperlink"), none.bind(py))?;
        obj.setattr(intern!(py, "_comment"), none.bind(py))?;
        ws_cells.set_item((cell.row, cell.col), obj)?;
    }
    Ok(())
}

/// Validates and computes `(effective_max_col, width)` for read-only / values tuple modes.
pub fn check_tuple_bounds(cells: &[CellData], min_col: i64, max_col: i64) -> Option<(i64, usize)> {
    if min_col < 0 || max_col < 0 {
        return None;
    }
    if cells.is_empty() && max_col == 0 {
        return Some((0, 0));
    }
    let eff_max = if max_col != 0 {
        max_col
    } else {
        cells.last()?.col
    };
    let width = eff_max.checked_add(1)?.checked_sub(min_col)?;
    if !(0..=18_278).contains(&width) {
        return None;
    }
    Some((eff_max, width as usize))
}

/// Builds a row tuple for `"values"` (`read_only_sheet` is `None`) or `"read_only"` mode.
pub fn build_tuple_row<'py>(
    ctx: &mut BuildCtx<'_, 'py>,
    read_only_sheet: Option<&Bound<'py, PyAny>>,
    min_col: i64,
    eff_max: i64,
    width: usize,
) -> PyResult<Bound<'py, PyTuple>> {
    let py = ctx.py;
    let mut slots: Vec<Option<Bound<'py, PyAny>>> = vec![None; width];

    for cell in &ctx.row.cells {
        if width > 0 && (min_col..=eff_max).contains(&cell.col) {
            let (val, dt) = build_cell_value(ctx, cell)?;
            let item = match read_only_sheet {
                Some(sheet) => make_read_only_cell(py, ctx.types, sheet, cell, val, dt)?,
                None => val,
            };
            let idx = (cell.col - min_col) as usize;
            if let Some(slot) = slots.get_mut(idx) {
                *slot = Some(item);
            }
        } else if cell_has_side_effect(cell.val) {
            let _ = build_cell_value(ctx, cell)?;
        }
    }

    let filler = match read_only_sheet {
        Some(_) => ctx.types.empty_cell.bind(py).clone(),
        None => py.None().into_bound(py),
    };
    let filled = slots
        .into_iter()
        .map(|slot| slot.unwrap_or_else(|| filler.clone()));
    PyTuple::new(py, filled)
}

fn make_read_only_cell<'py>(
    py: Python<'py>,
    types: &Types,
    sheet: &Bound<'py, PyAny>,
    cell: &CellData,
    val: Bound<'py, PyAny>,
    dt: DataType,
) -> PyResult<Bound<'py, PyAny>> {
    let obj = types
        .new_object
        .bind(py)
        .call1((types.read_only_cell.bind(py),))?;
    obj.setattr(intern!(py, "parent"), sheet)?;
    obj.setattr(intern!(py, "row"), cell.row)?;
    obj.setattr(intern!(py, "column"), cell.col)?;
    obj.setattr(intern!(py, "_value"), val)?;
    obj.setattr(intern!(py, "data_type"), data_type_py(py, dt))?;
    obj.setattr(intern!(py, "_style_id"), cell.style_id)?;
    Ok(obj)
}
