//! Construction of individual Python cell values, dates, and formula elements.

use pyo3::exceptions::{PyOverflowError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyString};
use pyo3::{IntoPyObjectExt, intern};

use crate::types::Types;

use super::build::BuildCtx;
use super::cell::CellData;
use super::cell_val::{CellVal, DataType};
use super::date::ExcelDate;
use super::value::Num;
use super::xml::TextRef;

/// Returns whether constructing `val` has Python side effects or may raise an exception.
pub fn cell_has_side_effect(val: CellVal) -> bool {
    matches!(
        val,
        CellVal::ComplexFormula { .. } | CellVal::IsoDate(_) | CellVal::ExcelDateFallback { .. }
    )
}

/// Builds the Python value and effective `DataType` for one parsed cell.
pub fn build_cell_value<'py>(
    ctx: &mut BuildCtx<'_, 'py>,
    cell: &CellData,
) -> PyResult<(Bound<'py, PyAny>, DataType)> {
    let py = ctx.py;
    let val = match cell.val {
        CellVal::None => py.None().into_bound(py),
        CellVal::Int(i) => i.into_bound_py_any(py)?,
        CellVal::Float(f) => PyFloat::new(py, f).into_any(),
        CellVal::Bool(b) => PyBool::new(py, b).to_owned().into_any(),
        CellVal::SharedStr(idx) => ctx.shared_strings.get_item(idx)?,
        CellVal::Text(tr) => {
            let s = tr.resolve(ctx.raw, &ctx.row.arena).unwrap_or("");
            PyString::new(py, s).into_any()
        }
        CellVal::IsoDate(tr) => {
            let s = tr.resolve(ctx.raw, &ctx.row.arena).unwrap_or("");
            ctx.types.from_iso8601.bind(py).call1((s,))?
        }
        CellVal::ExcelDate(dt) => build_excel_date(py, ctx.types, dt)?,
        CellVal::ExcelDateFallback { num, is_timedelta } => {
            return build_excel_date_fallback(ctx, cell, num, is_timedelta);
        }
        CellVal::SimpleFormula(tr) => build_simple_formula(ctx, tr),
        CellVal::ComplexFormula {
            text,
            attr_start,
            attr_len,
        } => build_complex_formula(ctx, cell, text, attr_start, attr_len)?,
    };
    Ok((val, cell.data_type))
}

fn build_simple_formula<'py>(ctx: &mut BuildCtx<'_, 'py>, tr: TextRef) -> Bound<'py, PyAny> {
    let py = ctx.py;
    let s = tr.resolve(ctx.raw, &ctx.row.arena).unwrap_or("");
    if s.is_empty() {
        return intern!(py, "=").clone().into_any();
    }
    ctx.scratch.clear();
    ctx.scratch.push('=');
    ctx.scratch.push_str(s);
    PyString::new(py, ctx.scratch).into_any()
}

fn build_excel_date<'py>(
    py: Python<'py>,
    types: &Types,
    dt: ExcelDate,
) -> PyResult<Bound<'py, PyAny>> {
    match dt {
        ExcelDate::Time(h, m, s, us) => types.time.bind(py).call1((h, m, s, us)),
        ExcelDate::DateTime(y, mo, d, 0, 0, 0, 0) => types.datetime.bind(py).call1((y, mo, d)),
        ExcelDate::DateTime(y, mo, d, h, m, s, us) => {
            types.datetime.bind(py).call1((y, mo, d, h, m, s, us))
        }
    }
}

fn build_excel_date_fallback<'py>(
    ctx: &BuildCtx<'_, 'py>,
    cell: &CellData,
    num: Num,
    is_timedelta: bool,
) -> PyResult<(Bound<'py, PyAny>, DataType)> {
    let py = ctx.py;
    let num_obj = match num {
        Num::Int(i) => i.into_bound_py_any(py)?,
        Num::Float(f) => PyFloat::new(py, f).into_any(),
    };
    match ctx
        .types
        .from_excel
        .bind(py)
        .call1((&num_obj, ctx.epoch, is_timedelta))
    {
        Ok(val) => Ok((val, DataType::D)),
        Err(err)
            if err.is_instance_of::<PyOverflowError>(py)
                || err.is_instance_of::<PyValueError>(py) =>
        {
            let coord = cell
                .coord_raw
                .and_then(|c| c.resolve(ctx.raw, &ctx.row.arena))
                .unwrap_or("None");
            let msg = format!(
                "Cell {coord} is marked as a date but the serial value {num_obj} is outside the limits for dates. The cell will be treated as an error."
            );
            py.import("warnings")?
                .call_method1(intern!(py, "warn"), (msg,))?;
            Ok((intern!(py, "#VALUE!").clone().into_any(), DataType::E))
        }
        Err(err) => Err(err),
    }
}

fn build_complex_formula<'py>(
    ctx: &BuildCtx<'_, 'py>,
    cell: &CellData,
    text: TextRef,
    attr_start: usize,
    attr_len: usize,
) -> PyResult<Bound<'py, PyAny>> {
    let py = ctx.py;
    let elem_cls = ctx.types.element.bind(py);
    let cell_tag = intern!(
        py,
        "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}c"
    );
    let f_tag = intern!(
        py,
        "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}f"
    );
    let c_el = if let Some(cr) = cell.coord_raw {
        let attrs = PyDict::new(py);
        let coord = cr.resolve(ctx.raw, &ctx.row.arena).unwrap_or("");
        attrs.set_item(intern!(py, "r"), coord)?;
        elem_cls.call1((cell_tag, attrs))?
    } else {
        elem_cls.call1((cell_tag,))?
    };
    let f_attrs = PyDict::new(py);
    let slice = ctx
        .row
        .formula_attrs
        .get(attr_start..attr_start + attr_len)
        .unwrap_or(&[]);
    for attr in slice {
        let k = attr.key.resolve(ctx.raw, &ctx.row.arena).unwrap_or("");
        let v = attr.val.resolve(ctx.raw, &ctx.row.arena).unwrap_or("");
        f_attrs.set_item(k, v)?;
    }
    let f_el = elem_cls.call1((f_tag, f_attrs))?;
    let f_text = text.resolve(ctx.raw, &ctx.row.arena).unwrap_or("");
    if !f_text.is_empty() {
        f_el.setattr(intern!(py, "text"), f_text)?;
    }
    c_el.call_method1(intern!(py, "append"), (f_el,))?;
    ctx.parser
        .call_method1(intern!(py, "parse_formula"), (c_el,))
}
