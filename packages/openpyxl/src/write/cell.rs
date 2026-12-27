//! Writing Python `Cell` and `MergedCell` instances to XML.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyFloat, PyInt, PyString};

use crate::stop::{Found, Stop};
use crate::write::xml::{self, CellPos};
use crate::write::{RowWriter, date, names, text};

struct StyleRef<'py> {
    obj: Bound<'py, PyAny>,
    bytes: Bound<'py, PyBytes>,
}

/// Writes a normal worksheet `Cell` or `MergedCell` into `out`.
pub fn write_cell(
    py: Python<'_>,
    writer: &mut RowWriter,
    cell: &Bound<'_, PyAny>,
    out: &mut Vec<u8>,
) -> Found<()> {
    let cls = cell.get_type();
    let cls_any = cls.as_any();
    if writer.types()?.cell.is(cls_any) {
        write_normal_cell(py, writer, cell, out)
    } else if writer.types()?.merged_cell.is(cls_any) {
        write_merged_cell(py, writer, cell, out)
    } else {
        Err(Stop::NotMine)
    }
}

/// Writes a styled `Cell` passed into a write-only row at `(col, row)`.
pub fn write_styled_cell_at(
    py: Python<'_>,
    writer: &mut RowWriter,
    cell: &Bound<'_, PyAny>,
    col: i64,
    row: i64,
    out: &mut Vec<u8>,
) -> Found<()> {
    if !names::is_valid_column(col) {
        return Err(Stop::NotMine);
    }
    check_plain_cell(py, writer, cell)?;
    let style_obj = cell.getattr(intern!(py, "_style"))?;
    let Some(bytes) = writer.read_style_bytes(py, &style_obj)? else {
        return Err(Stop::NotMine);
    };
    let value = cell.getattr(intern!(py, "_value"))?;
    let style = Some(StyleRef {
        obj: style_obj,
        bytes,
    });
    write_cell_body(py, writer, (col, row), style, cell, &value, out)
}

fn check_plain_cell(py: Python<'_>, writer: &RowWriter, cell: &Bound<'_, PyAny>) -> Found<()> {
    if !writer.is_sheet(&cell.getattr(intern!(py, "parent"))?)? {
        return Err(Stop::NotMine);
    }
    if !cell.getattr(intern!(py, "_comment"))?.is_none()
        || !cell.getattr(intern!(py, "_hyperlink"))?.is_none()
    {
        return Err(Stop::NotMine);
    }
    Ok(())
}

fn write_normal_cell(
    py: Python<'_>,
    writer: &mut RowWriter,
    cell: &Bound<'_, PyAny>,
    out: &mut Vec<u8>,
) -> Found<()> {
    check_plain_cell(py, writer, cell)?;
    let style_obj = cell.getattr(intern!(py, "_style"))?;
    let style = writer
        .read_style_bytes(py, &style_obj)?
        .map(|bytes| StyleRef {
            obj: style_obj,
            bytes,
        });
    let value = cell.getattr(intern!(py, "_value"))?;
    if value.is_none() && style.is_none() {
        return Ok(());
    }
    let coords = read_cell_coords(py, cell)?;
    write_cell_body(py, writer, coords, style, cell, &value, out)
}

fn write_merged_cell(
    py: Python<'_>,
    writer: &mut RowWriter,
    cell: &Bound<'_, PyAny>,
    out: &mut Vec<u8>,
) -> Found<()> {
    if !writer.is_sheet(&cell.getattr(intern!(py, "parent"))?)? {
        return Err(Stop::NotMine);
    }
    let style_obj = cell.getattr(intern!(py, "_style"))?;
    let Some(bytes) = writer.read_style_bytes(py, &style_obj)? else {
        return Ok(());
    };
    let (col, row) = read_cell_coords(py, cell)?;
    let id = writer.register_style(py, &style_obj, bytes.as_bytes())?;
    let pos = CellPos {
        col,
        row,
        style: Some(id),
    };
    xml::write_open_c(out, pos, Some("n"))?;
    xml::write_empty_c(out, writer.lxml());
    Ok(())
}

fn read_cell_coords(py: Python<'_>, cell: &Bound<'_, PyAny>) -> Found<(i64, i64)> {
    let col_obj = cell.getattr(intern!(py, "column"))?;
    let row_obj = cell.getattr(intern!(py, "row"))?;
    let Ok(col_int) = col_obj.cast_exact::<PyInt>() else {
        return Err(Stop::NotMine);
    };
    let Ok(row_int) = row_obj.cast_exact::<PyInt>() else {
        return Err(Stop::NotMine);
    };
    let Ok(col) = col_int.as_any().extract::<i64>() else {
        return Err(Stop::NotMine);
    };
    let Ok(row) = row_int.as_any().extract::<i64>() else {
        return Err(Stop::NotMine);
    };
    if !names::is_valid_column(col) {
        return Err(Stop::NotMine);
    }
    Ok((col, row))
}

fn resolve_style(
    py: Python<'_>,
    writer: &mut RowWriter,
    style: Option<StyleRef<'_>>,
) -> Found<Option<i64>> {
    match style {
        Some(s) => Ok(Some(writer.register_style(
            py,
            &s.obj,
            s.bytes.as_bytes(),
        )?)),
        None => Ok(None),
    }
}

fn data_type(py: Python<'_>, value: &Bound<'_, PyAny>) -> Found<&'static str> {
    let Ok(value) = value.cast_exact::<PyString>() else {
        return Err(Stop::NotMine);
    };
    let known = [
        (intern!(py, "n"), "n"),
        (intern!(py, "s"), "s"),
        (intern!(py, "f"), "f"),
        (intern!(py, "b"), "b"),
        (intern!(py, "d"), "d"),
        (intern!(py, "e"), "e"),
    ];
    if let Some((_, name)) = known.iter().find(|(object, _)| value.is(object)) {
        return Ok(name);
    }
    for (object, name) in known {
        if value.as_any().eq(object)? {
            return Ok(name);
        }
    }
    Err(Stop::NotMine)
}

fn write_cell_body(
    py: Python<'_>,
    writer: &mut RowWriter,
    (col, row): (i64, i64),
    style: Option<StyleRef<'_>>,
    cell: &Bound<'_, PyAny>,
    value: &Bound<'_, PyAny>,
    out: &mut Vec<u8>,
) -> Found<()> {
    let dt = data_type(py, &cell.getattr(intern!(py, "data_type"))?)?;
    if value.is_none() {
        return write_none_cell(py, writer, (col, row), style, dt, out);
    }
    match dt {
        "n" => write_numeric_cell(py, writer, (col, row), style, value, out),
        "b" => {
            let Ok(b) = value.cast_exact::<PyBool>() else {
                return Err(Stop::NotMine);
            };
            let id = resolve_style(py, writer, style)?;
            xml::write_bool_cell(
                out,
                CellPos {
                    col,
                    row,
                    style: id,
                },
                "b",
                b.is_true(),
            )
        }
        "s" | "f" | "e" => write_text_cell(py, writer, (col, row), style, dt, value, out),
        "d" => write_date_cell_obj(py, writer, (col, row), style, value, out),
        _ => Err(Stop::NotMine),
    }
}

fn write_none_cell(
    py: Python<'_>,
    writer: &mut RowWriter,
    (col, row): (i64, i64),
    style: Option<StyleRef<'_>>,
    dt: &str,
    out: &mut Vec<u8>,
) -> Found<()> {
    let xml_dt = match dt {
        "n" | "b" | "e" => Some(dt),
        "s" => Some("inlineStr"),
        "f" => None,
        _ => return Err(Stop::NotMine),
    };
    let id = resolve_style(py, writer, style)?;
    xml::write_open_c(
        out,
        CellPos {
            col,
            row,
            style: id,
        },
        xml_dt,
    )?;
    xml::write_empty_c(out, writer.lxml());
    Ok(())
}

fn write_numeric_cell(
    py: Python<'_>,
    writer: &mut RowWriter,
    (col, row): (i64, i64),
    style: Option<StyleRef<'_>>,
    value: &Bound<'_, PyAny>,
    out: &mut Vec<u8>,
) -> Found<()> {
    if let Ok(i) = value.cast_exact::<PyInt>() {
        let Ok(n) = i.as_any().extract::<i64>() else {
            return Err(Stop::NotMine);
        };
        let id = resolve_style(py, writer, style)?;
        xml::write_int_cell(
            out,
            CellPos {
                col,
                row,
                style: id,
            },
            n,
        )
    } else if let Ok(f) = value.cast_exact::<PyFloat>() {
        let id = resolve_style(py, writer, style)?;
        xml::write_float_cell(
            out,
            CellPos {
                col,
                row,
                style: id,
            },
            f.value(),
            writer.lxml(),
        )
    } else if let Ok(b) = value.cast_exact::<PyBool>() {
        let id = resolve_style(py, writer, style)?;
        xml::write_bool_cell(
            out,
            CellPos {
                col,
                row,
                style: id,
            },
            "n",
            b.is_true(),
        )
    } else {
        Err(Stop::NotMine)
    }
}

fn write_text_cell(
    py: Python<'_>,
    writer: &mut RowWriter,
    (col, row): (i64, i64),
    style: Option<StyleRef<'_>>,
    dt: &str,
    value: &Bound<'_, PyAny>,
    out: &mut Vec<u8>,
) -> Found<()> {
    let Ok(s) = value.cast_exact::<PyString>() else {
        return Err(Stop::NotMine);
    };
    let encoded = text::utf8(py, s)?;
    let content = encoded.as_str()?;
    let id = resolve_style(py, writer, style)?;
    let pos = CellPos {
        col,
        row,
        style: id,
    };
    let lxml = writer.lxml();
    match dt {
        "s" => xml::write_str_cell(out, pos, content, lxml),
        "f" => xml::write_formula_cell(out, pos, content, lxml),
        "e" => xml::write_error_cell(out, pos, content, lxml),
        _ => Err(Stop::NotMine),
    }
}

fn write_date_cell_obj(
    py: Python<'_>,
    writer: &mut RowWriter,
    (col, row): (i64, i64),
    style: Option<StyleRef<'_>>,
    value: &Bound<'_, PyAny>,
    out: &mut Vec<u8>,
) -> Found<()> {
    let Some(kind) = date::date_kind(writer.types()?, value) else {
        return Err(Stop::NotMine);
    };
    date::check_date_tz(py, kind, value)?;
    let epoch = writer.workbook_epoch(py)?;
    let id = resolve_style(py, writer, style)?;
    let pos = CellPos {
        col,
        row,
        style: id,
    };
    date::write_date_with_epoch(py, writer, pos, &epoch, value, out)
}
