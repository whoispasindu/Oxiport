//! Python references, target modes, and Phase 2 row dispatch for `SheetReader`.

use std::collections::HashSet;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString, PyTuple};
use pyo3::{IntoPyObjectExt, PyTraverseError, PyVisit, intern};

use crate::types::Types;

use super::build::{
    BuildCtx, bind_cells_row, build_dict_row, build_tuple_row, check_tuple_bounds,
    ensure_styles_cached, set_row_dimensions,
};
use super::date::EpochKind;
use super::row::RowData;

/// Output mode selected by the `target` argument of `SheetReader`.
#[derive(Clone, Copy, Debug)]
pub enum TargetMode {
    Dicts,
    Cells,
    Values { min_col: i64, max_col: i64 },
    ReadOnly { min_col: i64, max_col: i64 },
}

/// Result of target-specific Phase 1 checks before mutating Python.
#[derive(Clone, Copy, Debug)]
pub enum Precheck {
    Decline,
    Ready(Option<(i64, i64, usize)>),
}

/// Outcome of attempting to apply Phase 2 to a parsed ordinary row.
pub enum RowAction<'py> {
    EmitTuple(Bound<'py, PyAny>),
    BoundCells,
    Declined,
}

/// Python object references owned by `SheetReader`, cleared together on GC `__clear__`.
pub struct SheetPyRefs {
    pub types: Py<Types>,
    pub parser: Py<PyAny>,
    pub epoch: Py<PyAny>,
    pub shared_strings: Py<PyList>,
    pub row_dimensions: Py<PyAny>,
    pub ws_or_sheet: Option<Py<PyAny>>,
    pub ws_cells: Option<Py<PyDict>>,
    pub cell_styles: Option<Py<PyList>>,
    pub style_cache: Vec<Option<Py<PyBytes>>>,
}

impl SheetPyRefs {
    /// Visits every Python object reference for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.types)?;
        visit.call(&self.parser)?;
        visit.call(&self.epoch)?;
        visit.call(&self.shared_strings)?;
        visit.call(&self.row_dimensions)?;
        if let Some(ref obj) = self.ws_or_sheet {
            visit.call(obj)?;
        }
        if let Some(ref obj) = self.ws_cells {
            visit.call(obj)?;
        }
        if let Some(ref obj) = self.cell_styles {
            visit.call(obj)?;
        }
        for obj in self.style_cache.iter().flatten() {
            visit.call(obj)?;
        }
        Ok(())
    }

    /// Runs target-specific Phase 1 checks (bounds / style cache) before mutating Python.
    pub fn precheck_row(
        &mut self,
        py: Python<'_>,
        mode: TargetMode,
        row: &RowData,
    ) -> PyResult<Precheck> {
        match mode {
            TargetMode::Dicts => Ok(Precheck::Ready(None)),
            TargetMode::Values { min_col, max_col } | TargetMode::ReadOnly { min_col, max_col } => {
                Ok(match check_tuple_bounds(&row.cells, min_col, max_col) {
                    Some((eff_max, width)) => Precheck::Ready(Some((min_col, eff_max, width))),
                    None => Precheck::Decline,
                })
            }
            TargetMode::Cells => {
                let Some(ref cell_styles) = self.cell_styles else {
                    return Ok(Precheck::Decline);
                };
                let ok = ensure_styles_cached(
                    py,
                    self.types.bind(py).get(),
                    cell_styles.bind(py),
                    &mut self.style_cache,
                    &row.cells,
                )?;
                Ok(if ok {
                    Precheck::Ready(None)
                } else {
                    Precheck::Decline
                })
            }
        }
    }

    /// Executes Phase 2 Python mutations and object construction for one validated row.
    pub fn apply_row<'py>(
        &self,
        py: Python<'py>,
        mode: TargetMode,
        bounds: Option<(i64, i64, usize)>,
        raw: &str,
        row: &RowData,
        scratch: &mut String,
    ) -> PyResult<RowAction<'py>> {
        set_row_dimensions(py, self.row_dimensions.bind(py), raw, row)?;
        let mut ctx = BuildCtx {
            py,
            types: self.types.bind(py).get(),
            parser: self.parser.bind(py),
            epoch: self.epoch.bind(py),
            shared_strings: self.shared_strings.bind(py),
            raw,
            row,
            scratch,
        };
        match mode {
            TargetMode::Dicts => {
                let list = build_dict_row(&mut ctx)?;
                Ok(RowAction::EmitTuple(
                    (row.row_index, list).into_bound_py_any(py)?,
                ))
            }
            TargetMode::Cells => {
                let (Some(ws), Some(ws_cells)) = (&self.ws_or_sheet, &self.ws_cells) else {
                    return Ok(RowAction::Declined);
                };
                bind_cells_row(&mut ctx, ws.bind(py), ws_cells.bind(py), &self.style_cache)?;
                Ok(RowAction::BoundCells)
            }
            TargetMode::Values { .. } | TargetMode::ReadOnly { .. } => {
                let Some((min_col, eff_max, width)) = bounds else {
                    return Ok(RowAction::Declined);
                };
                let sheet = self.ws_or_sheet.as_ref().map(|sheet| sheet.bind(py));
                let cells = build_tuple_row(&mut ctx, sheet, min_col, eff_max, width)?;
                Ok(RowAction::EmitTuple(
                    (row.row_index, cells).into_bound_py_any(py)?,
                ))
            }
        }
    }
}

/// Initial parser settings and references extracted once when creating `SheetReader`.
pub struct SheetInit {
    pub refs: SheetPyRefs,
    pub data_only: bool,
    pub rich_text: bool,
    pub epoch_kind: EpochKind,
    pub date_formats: HashSet<u32>,
    pub timedelta_formats: HashSet<u32>,
    pub target_mode: TargetMode,
    pub decline_all_rows: bool,
}

/// Reads initial settings and references from `parser` and `target`.
pub fn init_sheet(
    py: Python<'_>,
    types: Py<Types>,
    parser: &Bound<'_, PyAny>,
    target: Option<&Bound<'_, PyAny>>,
) -> PyResult<SheetInit> {
    let data_only = parser.getattr(intern!(py, "data_only"))?.is_truthy()?;
    let rich_text = parser.getattr(intern!(py, "rich_text"))?.is_truthy()?;
    let epoch_obj = parser.getattr(intern!(py, "epoch"))?;
    let epoch_kind = detect_epoch(py, types.bind(py).get(), &epoch_obj)?;
    let (date_formats, bad_dates) =
        collect_format_set(&parser.getattr(intern!(py, "date_formats"))?)?;
    let (timedelta_formats, bad_td) =
        collect_format_set(&parser.getattr(intern!(py, "timedelta_formats"))?)?;
    let shared_strings = parser
        .getattr(intern!(py, "shared_strings"))?
        .cast_into::<PyList>()?;
    let row_dimensions = parser.getattr(intern!(py, "row_dimensions"))?;
    let tgt = parse_target(py, target)?;

    Ok(SheetInit {
        refs: SheetPyRefs {
            types,
            parser: parser.clone().unbind(),
            epoch: epoch_obj.unbind(),
            shared_strings: shared_strings.unbind(),
            row_dimensions: row_dimensions.unbind(),
            ws_or_sheet: tgt.ws_or_sheet,
            ws_cells: tgt.ws_cells,
            cell_styles: tgt.cell_styles,
            style_cache: Vec::new(),
        },
        data_only,
        rich_text,
        epoch_kind,
        date_formats,
        timedelta_formats,
        target_mode: tgt.mode,
        decline_all_rows: bad_dates || bad_td || tgt.bad,
    })
}

fn detect_epoch(py: Python<'_>, types: &Types, epoch: &Bound<'_, PyAny>) -> PyResult<EpochKind> {
    if epoch.eq(types.windows_epoch.bind(py))? {
        Ok(EpochKind::Windows)
    } else if epoch.eq(types.mac_epoch.bind(py))? {
        Ok(EpochKind::Mac)
    } else {
        Ok(EpochKind::Other)
    }
}

fn collect_format_set(obj: &Bound<'_, PyAny>) -> PyResult<(HashSet<u32>, bool)> {
    let mut set = HashSet::new();
    let Ok(iter) = obj.try_iter() else {
        return Ok((set, true));
    };
    for item in iter {
        match item?.extract::<i64>() {
            Ok(v) if (0..=999_999_999).contains(&v) => {
                set.insert(v as u32);
            }
            Ok(_) => {}
            Err(_) => return Ok((set, true)),
        }
    }
    Ok((set, false))
}

struct ParsedTarget {
    mode: TargetMode,
    ws_or_sheet: Option<Py<PyAny>>,
    ws_cells: Option<Py<PyDict>>,
    cell_styles: Option<Py<PyList>>,
    bad: bool,
}

impl ParsedTarget {
    fn plain(mode: TargetMode, bad: bool) -> Self {
        Self {
            mode,
            ws_or_sheet: None,
            ws_cells: None,
            cell_styles: None,
            bad,
        }
    }
}

fn parse_target(py: Python<'_>, target: Option<&Bound<'_, PyAny>>) -> PyResult<ParsedTarget> {
    let Some(obj) = target else {
        return Ok(ParsedTarget::plain(TargetMode::Dicts, false));
    };
    let tup = obj.cast::<PyTuple>()?;
    let kind = tup.get_item(0)?;
    let kind = kind.cast_exact::<PyString>()?.to_cow()?;
    match kind.as_ref() {
        "cells" => parse_cells_target(py, tup),
        "values" | "read_only" => parse_tuple_target(tup, kind == "values"),
        _ => Ok(ParsedTarget::plain(TargetMode::Dicts, true)),
    }
}

fn parse_cells_target(py: Python<'_>, tup: &Bound<'_, PyTuple>) -> PyResult<ParsedTarget> {
    let ws = tup.get_item(1)?;
    let ws_cells = ws.getattr(intern!(py, "_cells"))?.cast_into::<PyDict>()?;
    let styles_any = ws
        .getattr(intern!(py, "parent"))?
        .getattr(intern!(py, "_cell_styles"))?;
    let Ok(styles) = styles_any.cast_into::<PyList>() else {
        return Ok(ParsedTarget::plain(TargetMode::Cells, true));
    };
    Ok(ParsedTarget {
        mode: TargetMode::Cells,
        ws_or_sheet: Some(ws.unbind()),
        ws_cells: Some(ws_cells.unbind()),
        cell_styles: Some(styles.unbind()),
        bad: false,
    })
}

fn parse_tuple_target(tup: &Bound<'_, PyTuple>, values_only: bool) -> PyResult<ParsedTarget> {
    let sheet = (!values_only)
        .then(|| tup.get_item(1).map(Bound::unbind))
        .transpose()?;
    let (min_col, max_col, bad) = match (
        tup.get_item(2)?.extract::<i64>(),
        tup.get_item(3)?.extract::<i64>(),
    ) {
        (Ok(a), Ok(b)) => (a, b, false),
        _ => (0, 0, true),
    };
    let mode = if values_only {
        TargetMode::Values { min_col, max_col }
    } else {
        TargetMode::ReadOnly { min_col, max_col }
    };
    Ok(ParsedTarget {
        ws_or_sheet: sheet,
        ..ParsedTarget::plain(mode, bad)
    })
}
