//! Renders the bodies of LaTeX and MediaWiki tables.

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::format::{self, Grid};
use crate::options::{self, req};
use crate::stop::{Found, Watch};
use crate::types::{Classes, HRule};

/// Row count above which rendering releases Python.
pub const DETACH_ROWS: usize = 64;

/// Reads and formats rows shared by the export formats.
pub fn grid(
    table: &Bound<'_, PyAny>,
    rows: &Bound<'_, PyAny>,
    classes: &Classes,
) -> Found<(Vec<String>, Grid)> {
    let dict = options::open_table(table, classes)?;
    let spec = format::read_format_spec(&dict, classes)?;
    let grid = format::format_rows(format::list(rows)?, &spec)?;
    Ok((spec.field_names, grid))
}

/// Renders LaTeX rows and the closing lines.
pub fn latex(
    table: &Bound<'_, PyAny>,
    opts: &Bound<'_, PyDict>,
    rows: &Bound<'_, PyAny>,
    fields: &Bound<'_, PyAny>,
    formatted: bool,
    classes: &Classes,
) -> Found<String> {
    let py = table.py();
    let rule = if formatted && options::read_bool(&req(opts, pyo3::intern!(py, "border"))?)? {
        options::read_hrule(&req(opts, pyo3::intern!(py, "hrules"))?, classes)?
    } else {
        HRule::None
    };
    let (names, grid) = grid(table, rows, classes)?;
    let selected = options::read_selected(&names, fields, false)?;
    let work = || latex_lines(&grid, &selected, rule);
    if grid.nrows >= DETACH_ROWS {
        py.detach(work)
    } else {
        work()
    }
}

fn latex_lines(grid: &Grid, selected: &[bool], rule: HRule) -> Found<String> {
    let mut out = String::new();
    let mut watch = Watch::default();
    for row in grid.rows() {
        watch.step()?;
        out.push_str("\r\n");
        join_selected(&mut out, row, selected, " & ", "")?;
        out.push_str(" \\\\");
        if rule == HRule::All {
            out.push_str("\r\n\\hline");
        }
    }
    if rule == HRule::Frame {
        out.push_str("\r\n\\hline");
    }
    out.push_str("\r\n\\end{tabular}");
    Ok(out)
}

/// Renders MediaWiki rows and the closing line.
pub fn mediawiki(
    table: &Bound<'_, PyAny>,
    fields: &Bound<'_, PyAny>,
    rows: &Bound<'_, PyAny>,
    classes: &Classes,
) -> Found<String> {
    let (names, grid) = grid(table, rows, classes)?;
    let selected = options::read_selected(&names, fields, false)?;
    let work = || wiki_lines(&grid, &selected);
    if grid.nrows >= DETACH_ROWS {
        table.py().detach(work)
    } else {
        work()
    }
}

fn wiki_lines(grid: &Grid, selected: &[bool]) -> Found<String> {
    let mut out = String::new();
    let mut watch = Watch::default();
    for row in grid.rows() {
        watch.step()?;
        out.push_str("\n|-");
        join_selected(&mut out, row, selected, " || ", "\n| ")?;
    }
    out.push_str("\n|}");
    Ok(out)
}

fn join_selected<'a>(
    out: &mut String,
    row: &[String],
    selected: &[bool],
    sep: &'a str,
    mut prefix: &'a str,
) -> Found<()> {
    let mut watch = Watch::default();
    for (cell, keep) in row.iter().zip(selected) {
        watch.step()?;
        if *keep {
            out.push_str(prefix);
            out.push_str(cell);
            prefix = sep;
        }
    }
    Ok(())
}
