//! Writing a row of plain Python values in write-only mode.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyFloat, PyInt, PyList, PyString, PyTuple};

use crate::stop::{Found, Stop};
use crate::write::xml::CellPos;
use crate::write::{RowWriter, cell, date, names, text, xml};

/// Excel formula error literals recognized by `Cell._bind_value`.
const ERROR_CODES: [&str; 7] = [
    "#NULL!", "#DIV/0!", "#VALUE!", "#REF!", "#NAME?", "#NUM!", "#N/A",
];

/// Serializes a list or tuple of plain values as one `<row>...</row>` byte string.
pub fn write_values(
    py: Python<'_>,
    writer: &mut RowWriter,
    row: &Bound<'_, PyAny>,
    row_index: &Bound<'_, PyAny>,
    buf: &mut Vec<u8>,
) -> Found<Py<PyBytes>> {
    let Ok(idx_int) = row_index.cast_exact::<PyInt>() else {
        return Err(Stop::NotMine);
    };
    let Ok(row_idx) = idx_int.as_any().extract::<i64>() else {
        return Err(Stop::NotMine);
    };
    if let Ok(list) = row.cast_exact::<PyList>() {
        write_seq(py, writer, list.iter(), row_idx, buf)
    } else if let Ok(tup) = row.cast_exact::<PyTuple>() {
        write_seq(py, writer, tup.iter(), row_idx, buf)
    } else {
        Err(Stop::NotMine)
    }
}

fn write_seq<'py, I>(
    py: Python<'py>,
    writer: &mut RowWriter,
    items: I,
    row_idx: i64,
    buf: &mut Vec<u8>,
) -> Found<Py<PyBytes>>
where
    I: Iterator<Item = Bound<'py, PyAny>>,
{
    writer.watch_step()?;
    let dims = writer.sheet_row_dimensions(py)?;
    xml::write_row_open(py, &dims, row_idx, buf)?;
    let mut touched: Vec<(Bound<'py, PyAny>, i64)> = Vec::new();
    let mut col: i64 = 0;
    for item in items {
        let Some(next_col) = col.checked_add(1) else {
            return Err(Stop::NotMine);
        };
        col = next_col;
        if item.is_none() {
            continue;
        }
        if write_one_value(py, writer, &item, col, row_idx, buf)? {
            touched.push((item, col));
        }
    }
    buf.extend_from_slice(b"</row>");
    for (cell_obj, cell_col) in touched {
        cell_obj.setattr(intern!(py, "column"), cell_col)?;
        cell_obj.setattr(intern!(py, "row"), row_idx)?;
    }
    Ok(PyBytes::new(py, buf).unbind())
}

fn write_one_value(
    py: Python<'_>,
    writer: &mut RowWriter,
    item: &Bound<'_, PyAny>,
    col: i64,
    row_idx: i64,
    buf: &mut Vec<u8>,
) -> Found<bool> {
    let lxml = writer.lxml();
    let pos = CellPos {
        col,
        row: row_idx,
        style: None,
    };
    if let Ok(i) = item.cast_exact::<PyInt>() {
        let Ok(n) = i.as_any().extract::<i64>() else {
            return Err(Stop::NotMine);
        };
        xml::write_int_cell(buf, pos, n)?;
        return Ok(false);
    }
    if let Ok(f) = item.cast_exact::<PyFloat>() {
        xml::write_float_cell(buf, pos, f.value(), lxml)?;
        return Ok(false);
    }
    if let Ok(s) = item.cast_exact::<PyString>() {
        write_str_value(py, s, pos, lxml, buf)?;
        return Ok(false);
    }
    if let Ok(b) = item.cast_exact::<PyBool>() {
        xml::write_bool_cell(buf, pos, "b", b.is_true())?;
        return Ok(false);
    }
    if let Some(kind) = date::date_kind(writer.types()?, item) {
        write_date_value(py, writer, kind, item, (col, row_idx), buf)?;
        return Ok(false);
    }
    if writer.types()?.cell.is(item.get_type().as_any()) {
        cell::write_styled_cell_at(py, writer, item, col, row_idx, buf)?;
        return Ok(true);
    }
    Err(Stop::NotMine)
}

fn write_str_value(
    py: Python<'_>,
    s: &Bound<'_, PyString>,
    pos: CellPos,
    lxml: bool,
    buf: &mut Vec<u8>,
) -> Found<()> {
    let encoded = text::utf8(py, s)?;
    let cut = text::truncate_chars(encoded.as_str()?, text::MAX_TEXT_CHARS);
    if cut.len() > 1 && cut.starts_with('=') {
        xml::write_formula_cell(buf, pos, cut, lxml)
    } else if is_error_code(cut) {
        xml::write_error_cell(buf, pos, cut, lxml)
    } else {
        xml::write_str_cell(buf, pos, cut, lxml)
    }
}

fn write_date_value(
    py: Python<'_>,
    writer: &mut RowWriter,
    kind: date::DateKind,
    item: &Bound<'_, PyAny>,
    (col, row): (i64, i64),
    buf: &mut Vec<u8>,
) -> Found<()> {
    if !names::is_valid_column(col) {
        return Err(Stop::NotMine);
    }
    date::check_date_tz(py, kind, item)?;
    let epoch = writer.workbook_epoch(py)?;
    let style_id = writer.date_style(py, kind, item)?;
    let pos = CellPos {
        col,
        row,
        style: Some(style_id),
    };
    date::write_date_with_epoch(py, writer, pos, &epoch, item, buf)
}

fn is_error_code(value: &str) -> bool {
    value.starts_with('#') && ERROR_CODES.contains(&value)
}
