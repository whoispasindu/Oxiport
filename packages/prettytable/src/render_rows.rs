//! Dispatches data row rendering and implements the fast single-line ASCII row renderer.

use pyo3::prelude::*;

use crate::format::Grid;
use crate::render_general::render_general_body;
use crate::ruler::{Ruler, justify_ascii};
use crate::stop::{Found, Stop, Watch};
use crate::text;
use crate::types::{HRule, TextConfig, VRule};

/// Row count above which pure-ASCII rendering detaches from the GIL.
const DETACH_ROWS: usize = 64;

/// Horizontal rules passed to row rendering.
#[derive(Clone, Copy)]
pub struct RowRules<'a> {
    pub hrule: &'a str,
    pub bottom_hrule: &'a str,
}

/// Shared inputs for rendering all data rows.
pub struct RowCtx<'a> {
    pub grid: &'a Grid,
    pub dividers: &'a [bool],
    pub cfg: &'a TextConfig,
    pub widths: &'a [usize],
    pub rules: RowRules<'a>,
}

/// Renders all data rows into a single `\n`-joined block, or `None` if there are no rows.
pub fn render_rows(
    py: Python<'_>,
    ctx: &RowCtx<'_>,
    ruler: &mut Ruler<'_, '_>,
) -> Found<Option<String>> {
    if ctx.grid.nrows == 0 {
        return Ok(None);
    }
    if ctx.grid.ncols == 0 {
        return Err(Stop::NotMine);
    }
    check_zero_widths(ctx, ruler)?;
    if can_fast_render_rows(ctx.grid, ctx.cfg, ctx.widths)? {
        let body = if ctx.grid.nrows >= DETACH_ROWS {
            py.detach(|| render_fast_body(ctx))?
        } else {
            render_fast_body(ctx)?
        };
        return Ok(Some(body));
    }
    render_general_body(ctx, ruler).map(Some)
}

fn check_zero_widths(ctx: &RowCtx<'_>, ruler: &mut Ruler<'_, '_>) -> Found<()> {
    if !ctx.widths.contains(&0) {
        return Ok(());
    }
    let mut watch = Watch::default();
    for row in ctx.grid.rows() {
        for (col, (value, &width)) in row.iter().zip(ctx.widths).enumerate() {
            watch.step()?;
            if width == 0 {
                for raw in value.split('\n') {
                    watch.step()?;
                    let line = text::replace_none(raw, ctx.cfg.none_fmt.get(col));
                    if ruler.line_width(line)? > 0 {
                        return Err(Stop::NotMine);
                    }
                }
            }
        }
    }
    Ok(())
}

fn can_fast_render_rows(grid: &Grid, cfg: &TextConfig, widths: &[usize]) -> Found<bool> {
    if !cfg.selected.iter().any(|&flag| flag) {
        return Ok(false);
    }
    let mut watch = Watch::default();
    for row in grid.rows() {
        for (col, raw) in row.iter().enumerate() {
            watch.step()?;
            let text_val = text::replace_none(raw, cfg.none_fmt.get(col));
            let width = *widths.get(col).ok_or(Stop::NotMine)?;
            if !text::is_plain_ascii(text_val) || text_val.len() > width {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn render_fast_body(ctx: &RowCtx<'_>) -> Found<String> {
    let cols: Vec<usize> = ctx
        .cfg
        .selected
        .iter()
        .enumerate()
        .filter_map(|(idx, &flag)| flag.then_some(idx))
        .collect();
    let row_est = ctx
        .rules
        .hrule
        .len()
        .max(
            ctx.widths
                .iter()
                .copied()
                .fold(0usize, usize::saturating_add)
                .saturating_add(cols.len().saturating_mul(4)),
        )
        .saturating_add(2);
    let mut out = String::with_capacity(row_est.saturating_mul(ctx.grid.nrows).min(4 << 20));
    let mut watch = Watch::default();
    let mid_count = ctx
        .grid
        .nrows
        .saturating_sub(1)
        .min(ctx.dividers.len().saturating_sub(1));
    let mut first = true;
    for row_idx in 0..mid_count {
        watch.step()?;
        let row = ctx.grid.row(row_idx).ok_or(Stop::NotMine)?;
        push_fast_row(&mut out, &mut first, row, &cols, ctx, ctx.rules.hrule)?;
        if *ctx.dividers.get(row_idx).unwrap_or(&false) {
            out.push('\n');
            out.push_str(ctx.rules.hrule);
        }
    }
    let last_row = ctx.grid.row(ctx.grid.nrows - 1).ok_or(Stop::NotMine)?;
    push_fast_row(
        &mut out,
        &mut first,
        last_row,
        &cols,
        ctx,
        ctx.rules.bottom_hrule,
    )?;
    Ok(out)
}

fn push_fast_row(
    out: &mut String,
    first: &mut bool,
    row: &[String],
    cols: &[usize],
    ctx: &RowCtx<'_>,
    hrule: &str,
) -> Found<()> {
    let cfg = ctx.cfg;
    if !*first {
        out.push('\n');
    }
    *first = false;
    if cfg.border {
        if matches!(cfg.vrules, VRule::All | VRule::Frame) {
            out.push_str(&cfg.chars.self_vertical);
        } else {
            out.push(' ');
        }
    }
    let last_pos = cols.len().saturating_sub(1);
    for (pos, &col) in cols.iter().enumerate() {
        let raw = row.get(col).ok_or(Stop::NotMine)?;
        let cell = text::replace_none(raw, cfg.none_fmt.get(col));
        let width = *ctx.widths.get(col).ok_or(Stop::NotMine)?;
        let align = *cfg.align.get(col).ok_or(Stop::NotMine)?;
        text::push_spaces(out, cfg.lpad);
        justify_ascii(out, cell, width, align);
        text::push_spaces(out, cfg.rpad);
        push_fast_sep(out, pos == last_pos, cfg);
    }
    if cfg.border && cfg.hrules == HRule::All {
        out.push('\n');
        out.push_str(hrule);
    }
    Ok(())
}

fn push_fast_sep(out: &mut String, is_last: bool, cfg: &TextConfig) {
    if !cfg.border && !cfg.preserve_internal_border {
        return;
    }
    if is_last {
        if !cfg.border && cfg.preserve_internal_border {
            out.push(' ');
            return;
        }
        if cfg.border && cfg.vrules == VRule::Frame {
            out.push_str(&cfg.chars.opt_vertical);
            return;
        }
    }
    if cfg.vrules == VRule::All {
        out.push_str(&cfg.chars.self_vertical);
    } else {
        out.push(' ');
    }
}
