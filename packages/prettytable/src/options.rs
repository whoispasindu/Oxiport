//! Reads and validates shared `PrettyTable` attributes and rendering options.

use std::collections::HashSet;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFrozenSet, PyInt, PyList, PySet, PyString, PyTuple};

use crate::stop::{Found, Stop};
use crate::text;
use crate::types::{Align, Classes, HRule, VAlign, VRule};

/// Maximum padding width handled directly in Rust.
pub const MAX_PAD: usize = 10_000;
/// Maximum explicit column or table width handled directly in Rust.
pub const MAX_WIDTH: usize = 1_000_000;

const INSTANCE_OVERRIDES: &[&str] = &[
    "_format_rows",
    "_format_row",
    "_format_value",
    "_compute_widths",
    "_compute_table_width",
    "_get_padding_widths",
    "_stringify_hrule",
    "_stringify_title",
    "_stringify_header",
    "_stringify_row",
    "_justify",
    "field_names",
    "none_format",
    "max_width",
    "min_width",
    "min_table_width",
    "vertical_char",
    "left_junction_char",
    "right_junction_char",
    "junction_char",
    "add_row",
];

/// Verifies `table` is an exact `PrettyTable` with no overridden methods in `__dict__`.
pub fn open_table<'py>(table: &Bound<'py, PyAny>, classes: &Classes) -> Found<Bound<'py, PyDict>> {
    let dict = table_dict(table, classes)?;
    let py = table.py();
    for name in INSTANCE_OVERRIDES {
        if dict.contains(PyString::intern(py, name))? {
            return Err(Stop::NotMine);
        }
    }
    Ok(dict)
}

/// Reads the instance dictionary of an exact `PrettyTable`.
pub fn table_dict<'py>(table: &Bound<'py, PyAny>, classes: &Classes) -> Found<Bound<'py, PyDict>> {
    let py = table.py();
    if !table.get_type().is(&classes.pretty_table) {
        return Err(Stop::NotMine);
    }
    table
        .getattr(pyo3::intern!(py, "__dict__"))?
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)
}

/// Checks that `value` is a plain `dict` or exact `ObservableDict`.
pub fn as_table_dict<'py>(
    value: &Bound<'py, PyAny>,
    classes: &Classes,
) -> Found<Bound<'py, PyDict>> {
    let py = value.py();
    if !value.is_exact_instance_of::<PyDict>() {
        if !value.get_type().is(&classes.observable_dict) {
            return Err(Stop::NotMine);
        }
        let attrs = value.getattr(pyo3::intern!(py, "__dict__"))?;
        let attrs = attrs.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
        if attrs.contains(pyo3::intern!(py, "get"))? {
            return Err(Stop::NotMine);
        }
    }
    let dict = value.cast::<PyDict>().map_err(|_| Stop::NotMine)?;
    if dict
        .iter()
        .any(|(key, _)| !key.is_exact_instance_of::<PyString>())
    {
        return Err(Stop::NotMine);
    }
    Ok(dict.clone())
}

/// Reads an exact `bool` or exact `0`/`1` `int` flag.
pub fn read_bool(value: &Bound<'_, PyAny>) -> Found<bool> {
    if let Ok(flag) = value.cast_exact::<PyBool>() {
        return Ok(flag.is_true());
    }
    if let Ok(num) = value.cast_exact::<PyInt>() {
        return match num.extract::<i64>() {
            Ok(0) => Ok(false),
            Ok(1) => Ok(true),
            _ => Err(Stop::NotMine),
        };
    }
    Err(Stop::NotMine)
}

/// Reads a bounded non-negative exact `int`.
pub fn read_usize(value: &Bound<'_, PyAny>, limit: usize) -> Found<usize> {
    let num = value.cast_exact::<PyInt>().map_err(|_| Stop::NotMine)?;
    let parsed = num.extract::<usize>().map_err(|_| Stop::NotMine)?;
    if parsed > limit {
        return Err(Stop::NotMine);
    }
    Ok(parsed)
}

/// Reads an `HRuleStyle` enum or exact integer value.
pub fn read_hrule(value: &Bound<'_, PyAny>, classes: &Classes) -> Found<HRule> {
    if !value.is_exact_instance_of::<PyInt>() && !value.get_type().is(&classes.hrule_style) {
        return Err(Stop::NotMine);
    }
    match value.extract::<i64>().map_err(|_| Stop::NotMine)? {
        0 => Ok(HRule::Frame),
        1 => Ok(HRule::All),
        2 => Ok(HRule::None),
        3 => Ok(HRule::Header),
        _ => Err(Stop::NotMine),
    }
}

/// Reads a `VRuleStyle` enum or exact integer value.
pub fn read_vrule(value: &Bound<'_, PyAny>, classes: &Classes) -> Found<VRule> {
    if !value.is_exact_instance_of::<PyInt>() && !value.get_type().is(&classes.vrule_style) {
        return Err(Stop::NotMine);
    }
    match value.extract::<i64>().map_err(|_| Stop::NotMine)? {
        0 => Ok(VRule::Frame),
        1 => Ok(VRule::All),
        2 => Ok(VRule::None),
        _ => Err(Stop::NotMine),
    }
}

/// Reads `lpad` and `rpad` from `options`.
pub fn read_padding(options: &Bound<'_, PyDict>) -> Found<(usize, usize)> {
    let py = options.py();
    let pad = read_usize(&req(options, pyo3::intern!(py, "padding_width"))?, MAX_PAD)?;
    let lval = req(options, pyo3::intern!(py, "left_padding_width"))?;
    let rval = req(options, pyo3::intern!(py, "right_padding_width"))?;
    let lpad = if lval.is_none() {
        pad
    } else {
        read_usize(&lval, MAX_PAD)?
    };
    let rpad = if rval.is_none() {
        pad
    } else {
        read_usize(&rval, MAX_PAD)?
    };
    Ok((lpad, rpad))
}

/// Reads which columns are included by `options["fields"]`.
pub fn read_selected(
    field_names: &[String],
    fields_opt: &Bound<'_, PyAny>,
    empty_means_all: bool,
) -> Found<Vec<bool>> {
    if fields_opt.is_none() {
        return Ok(vec![true; field_names.len()]);
    }
    let set = read_field_set(fields_opt)?;
    if set.is_empty() {
        return Ok(vec![empty_means_all; field_names.len()]);
    }
    Ok(field_names.iter().map(|f| set.contains(f)).collect())
}

/// Reads per-column `align` values from `self._align`.
pub fn read_aligns(
    dict: &Bound<'_, PyDict>,
    field_names: &[String],
    classes: &Classes,
) -> Found<Vec<Align>> {
    let py = dict.py();
    let align_dict = as_table_dict(&req(dict, pyo3::intern!(py, "_align"))?, classes)?;
    let mut out = Vec::with_capacity(field_names.len());
    for field in field_names {
        let val = align_dict
            .get_item(PyString::new(py, field))?
            .ok_or(Stop::NotMine)?;
        let s = val.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        out.push(match &*text::read(s)? {
            "l" => Align::Left,
            "c" => Align::Center,
            "r" => Align::Right,
            _ => return Err(Stop::NotMine),
        });
    }
    Ok(out)
}

/// Reads per-column `valign` values from `self._valign`.
pub fn read_valigns(
    dict: &Bound<'_, PyDict>,
    field_names: &[String],
    classes: &Classes,
) -> Found<Vec<VAlign>> {
    let py = dict.py();
    let valign_dict = as_table_dict(&req(dict, pyo3::intern!(py, "_valign"))?, classes)?;
    let mut out = Vec::with_capacity(field_names.len());
    for field in field_names {
        let val = valign_dict
            .get_item(PyString::new(py, field))?
            .ok_or(Stop::NotMine)?;
        let s = val.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        out.push(match &*text::read(s)? {
            "t" => VAlign::Top,
            "m" => VAlign::Middle,
            "b" => VAlign::Bottom,
            _ => return Err(Stop::NotMine),
        });
    }
    Ok(out)
}

/// Fetches a required item from a dict, declining if absent.
pub fn req<'py>(
    dict: &Bound<'py, PyDict>,
    name: &Bound<'py, PyString>,
) -> Found<Bound<'py, PyAny>> {
    dict.get_item(name)?.ok_or(Stop::NotMine)
}

/// Reads an optional non-empty string (`None` or `""` becomes `None`).
pub fn read_nonempty_opt_str(value: &Bound<'_, PyAny>) -> Found<Option<String>> {
    if value.is_none() {
        return Ok(None);
    }
    let s = text::read_owned(value)?;
    Ok((!s.is_empty()).then_some(s))
}

fn read_field_set(fields_opt: &Bound<'_, PyAny>) -> Found<HashSet<String>> {
    let mut set = HashSet::new();
    if let Ok(list) = fields_opt.cast_exact::<PyList>() {
        for item in list.iter() {
            set.insert(text::read_owned(&item)?);
        }
    } else if let Ok(tuple) = fields_opt.cast_exact::<PyTuple>() {
        for item in tuple.iter() {
            set.insert(text::read_owned(&item)?);
        }
    } else if let Ok(py_set) = fields_opt.cast_exact::<PySet>() {
        for item in py_set.iter() {
            set.insert(text::read_owned(&item)?);
        }
    } else if let Ok(py_fset) = fields_opt.cast_exact::<PyFrozenSet>() {
        for item in py_fset.iter() {
            set.insert(text::read_owned(&item)?);
        }
    } else {
        return Err(Stop::NotMine);
    }
    Ok(set)
}
