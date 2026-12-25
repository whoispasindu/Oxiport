//! Widths of columns for `autofit()`.

use std::collections::HashMap;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyInt, PyString};

use crate::cell::{Cell, integer};
use crate::sheet::range;
use crate::table::Table;

/// The width of a digit, and of characters that Excel's table does not have.
const DIGIT: i64 = 7;
const UNKNOWN: i64 = 8;
/// The width of the arrow in the header of a filter.
const ARROW: i64 = 16;

/// The widths of characters.
struct Characters(HashMap<char, i64>);

impl Characters {
    fn new(widths: &Bound<'_, PyDict>) -> Option<Self> {
        let widths = widths
            .iter()
            .map(|(character, width)| Some((character.extract::<char>().ok()?, integer(&width)?)));
        widths.collect::<Option<_>>().map(Self)
    }

    /// The width of the longest line.
    fn measure(&self, text: &str) -> i64 {
        let width = |character| self.0.get(&character).copied().unwrap_or(UNKNOWN);
        let lines = text.split('\n').map(|line| line.chars().map(width).sum());
        lines.max().unwrap_or(0)
    }
}

/// The largest width in each column, in the order in which the columns come up. Gives nothing if the original
/// code has to do it.
pub fn widths<'py>(
    names: &Bound<'py, PyDict>,
    table: &Table,
    characters: &Bound<'py, PyDict>,
) -> PyResult<Option<Bound<'py, PyDict>>> {
    let py = names.py();
    let get = |name| names.get_item(name).ok().flatten();
    let filters = get(intern!(py, "filter_cells"));
    let date = get(intern!(py, "default_date_width"));
    let (Some(filters), Some(date), Some(characters), Some(strings), Some(rows), Some(columns)) = (
        filters
            .as_ref()
            .and_then(|filters| filters.cast::<PyDict>().ok()),
        date.as_ref().and_then(integer),
        Characters::new(characters),
        get(intern!(py, "str_table")),
        range(names, intern!(py, "dim_rowmin"), intern!(py, "dim_rowmax"))?,
        range(names, intern!(py, "dim_colmin"), intern!(py, "dim_colmax"))?,
    ) else {
        return Ok(None);
    };
    let strings = strings.getattr(intern!(py, "string_table"))?;
    let mut shared = HashMap::new();
    for (string, index) in strings.cast::<PyDict>()? {
        let text = string.cast_exact::<PyString>().ok();
        let text = text.and_then(|text| text.to_cow().ok());
        let (Some(text), Some(index)) = (text, integer(&index)) else {
            return Ok(None);
        };
        shared.insert(index, characters.measure(&text));
    }
    let widths = PyDict::new(py);
    let mut known = HashMap::<i64, i64>::new();
    for row in table
        .rows
        .iter()
        .filter(|row| (rows.0..=rows.1).contains(&row.number))
    {
        py.check_signals()?;
        for slot in &row.cells {
            if !(columns.0..=columns.1).contains(&slot.column) {
                continue;
            }
            let mut width = match &slot.cell {
                Cell::Shared(index) => match shared.get(index) {
                    Some(width) => *width,
                    None => return Ok(None),
                },
                Cell::Float(number) => written(PyFloat::new(py, *number).as_any())?,
                Cell::Integer(number) => written(number.into_pyobject(py)?.as_any())?,
                Cell::Number(number) => written(number.bind(py))?,
                Cell::Date(_) => date,
                Cell::Boolean(0) => 36,
                Cell::Boolean(_) => 31,
                Cell::Blank => 0,
                Cell::Formula(formula) => match &formula.1 {
                    Some(result) => match result_width(result.bind(py), &characters)? {
                        Some(width) => width,
                        None => return Ok(None),
                    },
                    None => 0,
                },
                Cell::Text(_) | Cell::Object(_) => return Ok(None),
            };
            let place = (row.number, slot.column);
            if width > 0 && !filters.is_empty() {
                let is_filter = filters.get_item(place)?.map(|value| value.is_truthy());
                if is_filter.transpose()?.unwrap_or(false) {
                    width += ARROW;
                }
            }
            let known = known.entry(slot.column).or_insert(0);
            if width > *known {
                *known = width;
                widths.set_item(slot.column, width)?;
            }
        }
    }
    Ok(Some(widths))
}

fn written(number: &Bound<'_, PyAny>) -> PyResult<i64> {
    let length = i64::try_from(number.str()?.len()?);
    Ok(length.unwrap_or(i64::MAX / DIGIT) * DIGIT)
}

fn result_width(result: &Bound<'_, PyAny>, characters: &Characters) -> PyResult<Option<i64>> {
    if result.is_exact_instance_of::<PyInt>() || result.is_exact_instance_of::<PyFloat>() {
        return Ok(Some(if result.gt(0)? { written(result)? } else { 0 }));
    }
    let text = result.cast_exact::<PyString>().ok();
    let text = text.and_then(|text| text.to_cow().ok());
    Ok(text
        .filter(|text| !text.contains('\n'))
        .map(|text| characters.measure(&text)))
}
