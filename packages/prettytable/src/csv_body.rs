//! Renders CSV rows with Python's default writer options.

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::format::Grid;
use crate::markup::{DETACH_ROWS, grid};
use crate::options::{self, req};
use crate::stop::{Found, Stop, Watch};
use crate::text;
use crate::types::Classes;

/// Renders the CSV rows after Python constructs the writer and writes the header.
pub fn render(
    table: &Bound<'_, PyAny>,
    opts: &Bound<'_, PyDict>,
    rows: &Bound<'_, PyAny>,
    delimiter: &Bound<'_, PyAny>,
    classes: &Classes,
) -> Found<String> {
    let delimiter = text::read_owned(delimiter)?;
    let mut chars = delimiter.chars();
    let delim = chars.next().ok_or(Stop::NotMine)?;
    if chars.next().is_some() || matches!(delim, '"' | '\r' | '\n' | '\0') {
        return Err(Stop::NotMine);
    }
    let (names, grid) = grid(table, rows, classes)?;
    let selected = options::read_selected(
        &names,
        &req(opts, pyo3::intern!(table.py(), "fields"))?,
        true,
    )?;
    let work = || build(&grid, &selected, delim);
    if grid.nrows >= DETACH_ROWS {
        table.py().detach(work)
    } else {
        work()
    }
}

fn build(grid: &Grid, selected: &[bool], delim: char) -> Found<String> {
    let mut out = String::new();
    let mut watch = Watch::default();
    let count = selected.iter().filter(|&&keep| keep).count();
    for row in grid.rows() {
        watch.step()?;
        let mut cells = row
            .iter()
            .zip(selected)
            .filter_map(|(cell, &keep)| keep.then_some(cell));
        if let Some(field) = cells.next() {
            push_field(&mut out, field, delim, count == 1);
            for field in cells {
                watch.step()?;
                out.push(delim);
                push_field(&mut out, field, delim, false);
            }
        }
        out.push_str("\r\n");
    }
    Ok(out)
}

fn push_field(out: &mut String, field: &str, delim: char, only: bool) {
    if (only && field.is_empty()) || field.contains([delim, '"', '\r', '\n']) {
        out.push('"');
        for (idx, part) in field.split('"').enumerate() {
            if idx > 0 {
                out.push_str("\"\"");
            }
            out.push_str(part);
        }
        out.push('"');
    } else {
        out.push_str(field);
    }
}
