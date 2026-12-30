//! Renders HTML data rows with Python's escaping rules.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use crate::format::{self, Grid};
use crate::markup::DETACH_ROWS;
use crate::options::{self, req};
use crate::stop::{Found, Stop, Watch};
use crate::types::{Align, Classes, VAlign};

/// Renders an HTML body after Python has built the opening markup.
pub fn render(
    table: &Bound<'_, PyAny>,
    opts: &Bound<'_, PyDict>,
    rows: &Bound<'_, PyAny>,
    linebreak: &str,
    padding: &Bound<'_, PyAny>,
    classes: &Classes,
) -> Found<String> {
    let py = table.py();
    let dict = options::open_table(table, classes)?;
    let spec = format::read_format_spec(&dict, classes)?;
    let selected = options::read_selected(
        &spec.field_names,
        &req(opts, pyo3::intern!(py, "fields"))?,
        true,
    )?;
    let escape = options::read_bool(&req(opts, pyo3::intern!(py, "escape_data"))?)?;
    let tags = cell_tags(&dict, &spec.field_names, &selected, padding, classes)?;
    let grid = format::format_rows(format::list(rows)?, &spec)?;
    let work = || build(&grid, &tags, linebreak, escape);
    if grid.nrows >= DETACH_ROWS {
        py.detach(work)
    } else {
        work()
    }
}

fn cell_tags(
    dict: &Bound<'_, PyDict>,
    fields: &[String],
    selected: &[bool],
    padding: &Bound<'_, PyAny>,
    classes: &Classes,
) -> Found<Vec<(usize, String)>> {
    if padding.is_none() {
        return Ok(selected
            .iter()
            .enumerate()
            .filter(|(_, keep)| **keep)
            .map(|(col, _)| (col, "\n            <td>".to_owned()))
            .collect());
    }
    let pads = padding.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
    let left = options::read_usize(&pads.get_item(0)?, options::MAX_PAD)?;
    let right = options::read_usize(&pads.get_item(1)?, options::MAX_PAD)?;
    let aligns = options::read_aligns(dict, fields, classes)?;
    let valigns = options::read_valigns(dict, fields, classes)?;
    let mut tags = Vec::new();
    for (col, ((&keep, align), valign)) in selected.iter().zip(aligns).zip(valigns).enumerate() {
        if !keep {
            continue;
        }
        let align = match align {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
        };
        let valign = match valign {
            VAlign::Top => "top",
            VAlign::Middle => "middle",
            VAlign::Bottom => "bottom",
        };
        tags.push((
            col,
            format!(
                "\n            <td style=\"padding-left: {left}em; padding-right: {right}em; \
            text-align: {align}; vertical-align: {valign}\">"
            ),
        ));
    }
    Ok(tags)
}

fn build(grid: &Grid, tags: &[(usize, String)], linebreak: &str, escape: bool) -> Found<String> {
    let overhead = tags
        .iter()
        .map(|(_, tag)| tag.len().saturating_add(14))
        .fold(30usize, usize::saturating_add);
    let mut out = String::with_capacity(grid.nrows.saturating_mul(overhead).min(4 << 20));
    let mut watch = Watch::default();
    for row in grid.rows() {
        watch.step()?;
        out.push_str("\n        <tr>");
        for (col, tag) in tags {
            watch.step()?;
            out.push_str(tag);
            let cell = row.get(*col).ok_or(Stop::NotMine)?;
            push_text(&mut out, cell, linebreak, escape, &mut watch)?;
            out.push_str("</td>");
        }
        out.push_str("\n        </tr>");
    }
    out.push_str("\n    </tbody>\n</table>");
    Ok(out)
}

fn push_text(
    out: &mut String,
    cell: &str,
    linebreak: &str,
    escape: bool,
    watch: &mut Watch,
) -> Found<()> {
    let mut rest = cell;
    loop {
        watch.step()?;
        let special = if escape {
            rest.find(['&', '<', '>', '"', '\'', '\n'])
        } else {
            rest.find('\n')
        };
        let Some(pos) = special else {
            out.push_str(rest);
            return Ok(());
        };
        let (prefix, suffix) = rest.split_at_checked(pos).ok_or(Stop::NotMine)?;
        out.push_str(prefix);
        out.push_str(match suffix.as_bytes().first() {
            Some(b'&') => "&amp;",
            Some(b'<') => "&lt;",
            Some(b'>') => "&gt;",
            Some(b'"') => "&quot;",
            Some(b'\'') => "&#x27;",
            Some(b'\n') => linebreak,
            _ => return Err(Stop::NotMine),
        });
        rest = suffix.get(1..).ok_or(Stop::NotMine)?;
    }
}
