//! General data row renderer supporting multiline cells, Unicode/ANSI widths, and wrapping.

use crate::render_rows::RowCtx;
use crate::ruler::Ruler;
use crate::stop::{Found, Stop, Watch};
use crate::text;
use crate::types::{HRule, TextConfig, VAlign, VRule};

/// Renders all data rows when any cell is multiline, non-ASCII, or requires wrapping.
pub fn render_general_body(ctx: &RowCtx<'_>, ruler: &mut Ruler<'_, '_>) -> Found<String> {
    let mut parts = Vec::with_capacity(ctx.grid.nrows);
    let mut watch = Watch::default();
    let mid_count = ctx
        .grid
        .nrows
        .saturating_sub(1)
        .min(ctx.dividers.len().saturating_sub(1));
    for row_idx in 0..mid_count {
        watch.step()?;
        let row = ctx.grid.row(row_idx).ok_or(Stop::NotMine)?;
        parts.push(render_general_row(row, ctx, ctx.rules.hrule, ruler)?);
        if *ctx.dividers.get(row_idx).unwrap_or(&false) {
            parts.push(ctx.rules.hrule.to_owned());
        }
    }
    let last_row = ctx.grid.row(ctx.grid.nrows - 1).ok_or(Stop::NotMine)?;
    parts.push(render_general_row(
        last_row,
        ctx,
        ctx.rules.bottom_hrule,
        ruler,
    )?);
    Ok(parts.join("\n"))
}

fn prepare_row_cells(
    row: &[String],
    cfg: &TextConfig,
    widths: &[usize],
    ruler: &mut Ruler<'_, '_>,
) -> Found<(Vec<Vec<String>>, usize)> {
    let mut cells = Vec::with_capacity(row.len());
    let mut row_height = 0usize;
    for (col, value) in row.iter().enumerate() {
        let width = *widths.get(col).ok_or(Stop::NotMine)?;
        let mut cell_lines = Vec::new();
        for raw_line in value.split('\n') {
            let line = text::replace_none(raw_line, cfg.none_fmt.get(col));
            if ruler.line_width(line)? > width {
                let wrapped = ruler.wrap_line(line, width, cfg.break_on_hyphens)?;
                cell_lines.extend(wrapped.split('\n').map(str::to_owned));
            } else {
                cell_lines.extend(line.split('\n').map(str::to_owned));
            }
        }
        row_height = row_height.max(cell_lines.len());
        cells.push(cell_lines);
    }
    if row_height == 0 {
        return Err(Stop::NotMine);
    }
    Ok((cells, row_height))
}

fn render_general_row(
    row: &[String],
    ctx: &RowCtx<'_>,
    hrule: &str,
    ruler: &mut Ruler<'_, '_>,
) -> Found<String> {
    let cfg = ctx.cfg;
    let (cells, row_height) = prepare_row_cells(row, cfg, ctx.widths, ruler)?;
    let mut bits: Vec<Vec<String>> = Vec::with_capacity(row_height);
    for _ in 0..row_height {
        let mut line_bits = Vec::new();
        if cfg.border {
            line_bits.push(if matches!(cfg.vrules, VRule::All | VRule::Frame) {
                cfg.chars.self_vertical.clone()
            } else {
                " ".to_owned()
            });
        }
        bits.push(line_bits);
    }
    for (col, cell_lines) in cells.iter().enumerate() {
        if !*cfg.selected.get(col).unwrap_or(&true) {
            continue;
        }
        fill_column_bits(&mut bits, cell_lines, col, ctx, ruler)?;
    }
    finalize_row_bits(&mut bits, cfg, hrule)?;
    let lines: Vec<String> = bits.into_iter().map(|line| line.concat()).collect();
    Ok(lines.join("\n"))
}

fn fill_column_bits(
    bits: &mut [Vec<String>],
    cell_lines: &[String],
    col: usize,
    ctx: &RowCtx<'_>,
    ruler: &Ruler<'_, '_>,
) -> Found<()> {
    let cfg = ctx.cfg;
    let width = *ctx.widths.get(col).ok_or(Stop::NotMine)?;
    let align = *cfg.align.get(col).ok_or(Stop::NotMine)?;
    let valign = *cfg.valign.get(col).ok_or(Stop::NotMine)?;
    let d_height = bits.len().saturating_sub(cell_lines.len());
    let top_pad = match valign {
        VAlign::Top => 0,
        VAlign::Middle => d_height / 2,
        VAlign::Bottom => d_height,
    };
    for (y, line_bits) in bits.iter_mut().enumerate() {
        let text_line = if y < top_pad || y >= top_pad + cell_lines.len() {
            ""
        } else {
            cell_lines.get(y - top_pad).map_or("", String::as_str)
        };
        let mut chunk =
            String::with_capacity(width.saturating_add(cfg.lpad + cfg.rpad).min(4 << 20));
        text::push_spaces(&mut chunk, cfg.lpad);
        ruler.justify_into(&mut chunk, text_line, width, align)?;
        text::push_spaces(&mut chunk, cfg.rpad);
        line_bits.push(chunk);
        if cfg.border || cfg.preserve_internal_border {
            line_bits.push(if cfg.vrules == VRule::All {
                cfg.chars.self_vertical.clone()
            } else {
                " ".to_owned()
            });
        }
    }
    Ok(())
}

fn finalize_row_bits(bits: &mut [Vec<String>], cfg: &TextConfig, hrule: &str) -> Found<()> {
    if !cfg.border && cfg.preserve_internal_border {
        let last = bits.last_mut().ok_or(Stop::NotMine)?;
        last.pop().ok_or(Stop::NotMine)?;
        last.push(" ".to_owned());
    }
    if cfg.border && cfg.vrules == VRule::Frame {
        for line_bits in bits.iter_mut() {
            line_bits.pop().ok_or(Stop::NotMine)?;
            line_bits.push(cfg.chars.opt_vertical.clone());
        }
    }
    if cfg.border && cfg.hrules == HRule::All {
        let last = bits.last_mut().ok_or(Stop::NotMine)?;
        last.push("\n".to_owned());
        last.push(hrule.to_owned());
    }
    Ok(())
}
