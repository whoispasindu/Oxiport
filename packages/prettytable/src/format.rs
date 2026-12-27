//! Formats ordinary Python table cells into strings.

use std::fmt::Write;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};

use crate::options::{MAX_PAD, as_table_dict, req};
use crate::stop::{Found, Stop, Watch};
use crate::text;
use crate::types::{Classes, FormatSpec, IntFmt};

/// Formatted cells stored flat in row-major order (`nrows * ncols`).
pub struct Grid {
    pub nrows: usize,
    pub ncols: usize,
    pub cells: Vec<String>,
}

impl Grid {
    /// Iterates over rows, including empty rows.
    pub fn rows(&self) -> impl Iterator<Item = &[String]> {
        (0..self.nrows).filter_map(|row| self.row(row))
    }

    /// Returns the slice of formatted cells for row `row_idx`.
    pub fn row(&self, row_idx: usize) -> Option<&[String]> {
        let start = row_idx.checked_mul(self.ncols)?;
        let end = start.checked_add(self.ncols)?;
        self.cells.get(start..end)
    }
}

/// Reads an exact list of rows.
pub fn list<'a, 'py>(rows: &'a Bound<'py, PyAny>) -> Found<&'a Bound<'py, PyList>> {
    rows.cast_exact::<PyList>().map_err(|_| Stop::NotMine)
}

/// Reads `field_names`, `int_format`, `float_format`, and verifies `custom_format` is empty.
pub fn read_format_spec<'py>(
    dict: &Bound<'py, PyDict>,
    classes: &Classes,
) -> Found<FormatSpec<'py>> {
    let py = dict.py();
    let custom = as_table_dict(&req(dict, pyo3::intern!(py, "_custom_format"))?, classes)?;
    if !custom.is_empty() {
        return Err(Stop::NotMine);
    }
    let field_names = read_field_names(dict)?;
    let int_dict = as_table_dict(&req(dict, pyo3::intern!(py, "_int_format"))?, classes)?;
    let float_dict = as_table_dict(&req(dict, pyo3::intern!(py, "_float_format"))?, classes)?;
    let mut int_fmt = Vec::with_capacity(field_names.len());
    let mut float_fmt = Vec::with_capacity(field_names.len());
    for field in &field_names {
        let key = PyString::new(py, field);
        int_fmt.push(match int_dict.get_item(&key)? {
            Some(val) => Some(parse_int_fmt(&val)?),
            None => None,
        });
        float_fmt.push(match float_dict.get_item(&key)? {
            Some(val) => {
                let raw = text::read_owned(&val)?;
                Some(PyString::new(py, &format!("%{raw}f")))
            }
            None => None,
        });
    }
    Ok(FormatSpec {
        field_names,
        int_fmt,
        float_fmt,
    })
}

fn read_field_names(dict: &Bound<'_, PyDict>) -> Found<Vec<String>> {
    let list = req(dict, pyo3::intern!(dict.py(), "_field_names"))?
        .cast_into_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    let mut names = Vec::with_capacity(list.len());
    for item in list.iter() {
        names.push(text::read_owned(&item)?);
    }
    Ok(names)
}

fn parse_int_fmt(value: &Bound<'_, PyAny>) -> Found<IntFmt> {
    let s = value.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let raw = text::read(s)?;
    if raw.is_empty() {
        return Ok(IntFmt {
            width: 0,
            zero_pad: false,
        });
    }
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Stop::NotMine);
    }
    let width = raw.parse::<usize>().map_err(|_| Stop::NotMine)?;
    if width > MAX_PAD {
        return Err(Stop::NotMine);
    }
    Ok(IntFmt {
        width,
        zero_pad: raw.starts_with('0'),
    })
}

/// Formats all cells of `rows` according to `spec`, declining on non-ordinary cells.
pub fn format_rows(rows: &Bound<'_, PyList>, spec: &FormatSpec<'_>) -> Found<Grid> {
    let nrows = rows.len();
    let ncols = spec.field_names.len();
    let total = nrows.checked_mul(ncols).ok_or(Stop::NotMine)?;
    let mut cells = Vec::new();
    cells.try_reserve_exact(total).map_err(|_| Stop::NotMine)?;
    let mut watch = Watch::default();
    for row_obj in rows.iter() {
        watch.step()?;
        if let Ok(list) = row_obj.cast_exact::<PyList>() {
            if list.len() != ncols {
                return Err(Stop::NotMine);
            }
            for (col, item) in list.iter().enumerate() {
                watch.step()?;
                cells.push(format_cell(&item, col, spec)?);
            }
        } else if let Ok(tuple) = row_obj.cast_exact::<PyTuple>() {
            if tuple.len() != ncols {
                return Err(Stop::NotMine);
            }
            for (col, item) in tuple.iter().enumerate() {
                watch.step()?;
                cells.push(format_cell(&item, col, spec)?);
            }
        } else {
            return Err(Stop::NotMine);
        }
    }
    Ok(Grid {
        nrows,
        ncols,
        cells,
    })
}

fn format_cell(value: &Bound<'_, PyAny>, col: usize, spec: &FormatSpec<'_>) -> Found<String> {
    if let Ok(s) = value.cast_exact::<PyString>() {
        let raw = text::read(s)?;
        return Ok(if raw.as_bytes().contains(&b'\t') {
            text::expand_tabs(&raw)
        } else {
            raw.into_owned()
        });
    }
    if value.is_none() {
        return Ok("None".to_owned());
    }
    let int_fmt = spec.int_fmt.get(col).copied().flatten();
    if let Ok(flag) = value.cast_exact::<PyBool>() {
        return Ok(match int_fmt {
            Some(fmt) => format_i64(i64::from(flag.is_true()), fmt),
            None => if flag.is_true() { "True" } else { "False" }.to_owned(),
        });
    }
    if let Ok(num) = value.cast_exact::<PyInt>() {
        return format_py_int(num, int_fmt);
    }
    if let Ok(num) = value.cast_exact::<PyFloat>() {
        let float_fmt = spec.float_fmt.get(col).and_then(Option::as_ref);
        return format_py_float(num, float_fmt);
    }
    Err(Stop::NotMine)
}

fn format_py_int(num: &Bound<'_, PyInt>, fmt: Option<IntFmt>) -> Found<String> {
    let val = num.extract::<i64>().map_err(|_| Stop::NotMine)?;
    Ok(match fmt {
        Some(int_fmt) => format_i64(val, int_fmt),
        None => val.to_string(),
    })
}

fn format_py_float(num: &Bound<'_, PyFloat>, fmt: Option<&Bound<'_, PyString>>) -> Found<String> {
    let py = num.py();
    match fmt {
        Some(fmt_str) => {
            let formatted = fmt_str
                .call_method1(pyo3::intern!(py, "__mod__"), (num,))
                .map_err(|_| Stop::NotMine)?;
            text::read_owned(&formatted)
        }
        None => {
            let s = num.str()?;
            Ok(text::read(&s)?.into_owned())
        }
    }
}

fn format_i64(value: i64, fmt: IntFmt) -> String {
    let mut digits = String::with_capacity(24);
    let _ = write!(digits, "{}", value.unsigned_abs());
    let negative = value < 0;
    let total = digits.len() + usize::from(negative);
    if fmt.width <= total {
        return if negative {
            let mut out = String::with_capacity(total);
            out.push('-');
            out.push_str(&digits);
            out
        } else {
            digits
        };
    }
    let pad = fmt.width - total;
    let mut out = String::with_capacity(fmt.width);
    if fmt.zero_pad {
        if negative {
            out.push('-');
        }
        out.extend(std::iter::repeat_n('0', pad));
    } else {
        text::push_spaces(&mut out, pad);
        if negative {
            out.push('-');
        }
    }
    out.push_str(&digits);
    out
}
