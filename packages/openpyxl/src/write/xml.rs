//! Low-level XML writers for `<row>` headers and `<c>` cells.

use pyo3::exceptions::PyKeyboardInterrupt;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::stop::{Found, Stop};
use crate::write::{names, number, text};

/// Position and optional style index of a cell being written.
#[derive(Clone, Copy)]
pub struct CellPos {
    pub col: i64,
    pub row: i64,
    pub style: Option<i64>,
}

/// Writes `<row r="..." ...>` using attributes from `dims` if present.
pub fn write_row_open(
    py: Python<'_>,
    dims: &Bound<'_, PyAny>,
    row_idx: i64,
    out: &mut Vec<u8>,
) -> Found<()> {
    let Ok(dict) = dims.cast::<PyDict>() else {
        return Err(Stop::NotMine);
    };
    if dict.is_empty() {
        write_simple_row_open(out, row_idx);
        return Ok(());
    }
    let Some(dim) = dict.get_item(row_idx)? else {
        write_simple_row_open(out, row_idx);
        return Ok(());
    };
    if dim.is_none() {
        return Err(Stop::NotMine);
    }
    let dim_dict = to_attr_dict(py, &dim)?;
    write_row_open_with_attrs(py, row_idx, &dim_dict, out)
}

fn write_simple_row_open(out: &mut Vec<u8>, row_idx: i64) {
    out.extend_from_slice(b"<row r=\"");
    number::write_decimal_i64(out, row_idx);
    out.extend_from_slice(b"\">");
}

fn to_attr_dict<'py>(py: Python<'py>, dim: &Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
    if let Ok(d) = dim.cast_exact::<PyDict>() {
        return Ok(d.clone());
    }
    let made = match py.get_type::<PyDict>().as_any().call1((dim,)) {
        Ok(obj) => obj,
        Err(err) if err.is_instance_of::<PyKeyboardInterrupt>(py) => {
            return Err(Stop::Raised(err));
        }
        Err(_) => return Err(Stop::NotMine),
    };
    match made.cast_exact::<PyDict>() {
        Ok(d) => Ok(d.clone()),
        Err(_) => Err(Stop::NotMine),
    }
}

fn write_row_open_with_attrs(
    py: Python<'_>,
    row_idx: i64,
    attrs: &Bound<'_, PyDict>,
    out: &mut Vec<u8>,
) -> Found<()> {
    let mut r_override: Option<String> = None;
    let mut extras: Vec<(String, String)> = Vec::new();
    for (k, v) in attrs.iter() {
        let Ok(ks) = k.cast_exact::<PyString>() else {
            return Err(Stop::NotMine);
        };
        let Ok(vs) = v.cast_exact::<PyString>() else {
            return Err(Stop::NotMine);
        };
        let (key, val) = (text::utf8(py, ks)?, text::utf8(py, vs)?);
        let (key, val) = (key.as_str()?, val.as_str()?);
        if !text::is_plain_attr_name(key) || !text::is_plain_attr_value(val) {
            return Err(Stop::NotMine);
        }
        if key == "r" {
            r_override = Some(val.to_owned());
        } else {
            extras.push((key.to_owned(), val.to_owned()));
        }
    }
    out.extend_from_slice(b"<row r=\"");
    if let Some(r_val) = r_override {
        out.extend_from_slice(r_val.as_bytes());
    } else {
        number::write_decimal_i64(out, row_idx);
    }
    out.push(b'"');
    for (k, v) in extras {
        out.push(b' ');
        out.extend_from_slice(k.as_bytes());
        out.extend_from_slice(b"=\"");
        out.extend_from_slice(v.as_bytes());
        out.push(b'"');
    }
    out.push(b'>');
    Ok(())
}

/// Writes `<c r="..." [s="..."] [t="..."]` without closing the start tag.
pub fn write_open_c(out: &mut Vec<u8>, pos: CellPos, data_type: Option<&str>) -> Found<()> {
    out.extend_from_slice(b"<c r=\"");
    names::write_coordinate(out, pos.col, pos.row)?;
    out.push(b'"');
    if let Some(id) = pos.style {
        out.extend_from_slice(b" s=\"");
        number::write_decimal_i64(out, id);
        out.push(b'"');
    }
    if let Some(dt) = data_type {
        out.extend_from_slice(b" t=\"");
        out.extend_from_slice(dt.as_bytes());
        out.push(b'"');
    }
    Ok(())
}

/// Closes an empty `<c ...` element in lxml or ElementTree style.
pub fn write_empty_c(out: &mut Vec<u8>, lxml: bool) {
    out.extend_from_slice(if lxml { b"></c>" } else { b" />" });
}

/// Writes a numeric integer cell.
pub fn write_int_cell(out: &mut Vec<u8>, pos: CellPos, value: i64) -> Found<()> {
    write_open_c(out, pos, Some("n"))?;
    out.extend_from_slice(b"><v>");
    number::write_int(out, value);
    out.extend_from_slice(b"</v></c>");
    Ok(())
}

/// Writes a numeric float cell, including NaN and infinities.
pub fn write_float_cell(out: &mut Vec<u8>, pos: CellPos, value: f64, lxml: bool) -> Found<()> {
    write_open_c(out, pos, Some("n"))?;
    if value.is_finite() {
        out.extend_from_slice(b"><v>");
        number::write_float(out, value);
        out.extend_from_slice(b"</v></c>");
    } else {
        out.extend_from_slice(if lxml { b"><v></v></c>" } else { b"><v /></c>" });
    }
    Ok(())
}

/// Writes a boolean cell with data type `"b"` or `"n"`.
pub fn write_bool_cell(out: &mut Vec<u8>, pos: CellPos, data_type: &str, value: bool) -> Found<()> {
    write_open_c(out, pos, Some(data_type))?;
    out.extend_from_slice(if value {
        b"><v>1</v></c>"
    } else {
        b"><v>0</v></c>"
    });
    Ok(())
}

/// Writes an inline string cell.
pub fn write_str_cell(out: &mut Vec<u8>, pos: CellPos, text: &str, lxml: bool) -> Found<()> {
    write_open_c(out, pos, Some("inlineStr"))?;
    if text.is_empty() {
        write_empty_c(out, lxml);
        return Ok(());
    }
    out.extend_from_slice(b"><is><t");
    if text::preserve_space(text, lxml) {
        out.extend_from_slice(b" xml:space=\"preserve\"");
    }
    out.push(b'>');
    text::write_escaped(out, text, lxml)?;
    out.extend_from_slice(b"</t></is></c>");
    Ok(())
}

/// Writes a formula cell whose value starts with its leading `=` character.
pub fn write_formula_cell(out: &mut Vec<u8>, pos: CellPos, text: &str, lxml: bool) -> Found<()> {
    write_open_c(out, pos, None)?;
    if text.is_empty() {
        write_empty_c(out, lxml);
        return Ok(());
    }
    let body = match text.chars().next() {
        Some(first) => text.get(first.len_utf8()..).unwrap_or(""),
        None => "",
    };
    if body.is_empty() {
        out.extend_from_slice(if lxml {
            b"><f></f><v></v></c>"
        } else {
            b"><f /><v /></c>"
        });
    } else {
        out.extend_from_slice(b"><f>");
        text::write_escaped(out, body, lxml)?;
        out.extend_from_slice(if lxml {
            b"</f><v></v></c>"
        } else {
            b"</f><v /></c>"
        });
    }
    Ok(())
}

/// Writes an error cell such as `#N/A`.
pub fn write_error_cell(out: &mut Vec<u8>, pos: CellPos, text: &str, lxml: bool) -> Found<()> {
    write_open_c(out, pos, Some("e"))?;
    if text.is_empty() {
        write_empty_c(out, lxml);
        return Ok(());
    }
    out.extend_from_slice(b"><v>");
    text::write_escaped(out, text, lxml)?;
    out.extend_from_slice(b"</v></c>");
    Ok(())
}
