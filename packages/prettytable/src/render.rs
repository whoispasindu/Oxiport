//! Renders plain-text table chrome (title, header, orgmode) and orchestrates row rendering.

use pyo3::prelude::*;

use crate::format::Grid;
use crate::hrule::{build_hrule, replace_junctions};
use crate::render_rows::{RowCtx, RowRules, render_rows};
use crate::ruler::Ruler;
use crate::stop::{Found, Stop};
use crate::text;
use crate::types::{Align, HRule, TextConfig, VRule};

/// Rendered plain-text output plus the middle horizontal rule for `self._hrule`.
pub struct RenderedText {
    pub output: String,
    pub hrule: String,
}

/// Renders the entire plain-text table string along with `self._hrule`.
pub fn render_table(
    py: Python<'_>,
    grid: &Grid,
    dividers: &[bool],
    cfg: &TextConfig,
    widths: &[usize],
    ruler: &mut Ruler<'_, '_>,
) -> Found<RenderedText> {
    let hrule = build_hrule(
        cfg,
        widths,
        cfg.vrules,
        &cfg.chars.horizontal,
        &cfg.chars.mid,
    )?;
    let mut prefix = Vec::new();
    append_title_and_header(py, &mut prefix, cfg, widths, &hrule, ruler)?;
    let bottom_hrule = if cfg.border && matches!(cfg.hrules, HRule::All | HRule::Frame) {
        build_hrule(
            cfg,
            widths,
            cfg.vrules,
            &cfg.chars.horizontal,
            &cfg.chars.bottom,
        )?
    } else {
        String::new()
    };
    let ctx = RowCtx {
        grid,
        dividers,
        cfg,
        widths,
        rules: RowRules {
            hrule: &hrule,
            bottom_hrule: &bottom_hrule,
        },
    };
    let body = render_rows(py, &ctx, ruler)?;
    let (mut output, has_lines) = assemble_output(&prefix, body.as_deref(), cfg, &bottom_hrule);
    if cfg.orgmode && has_lines {
        output = apply_orgmode(&output, cfg)?;
    }
    Ok(RenderedText { output, hrule })
}

fn append_title_and_header(
    py: Python<'_>,
    lines: &mut Vec<String>,
    cfg: &TextConfig,
    widths: &[usize],
    hrule: &str,
    ruler: &mut Ruler<'_, '_>,
) -> Found<()> {
    if let Some(title) = &cfg.effective_title {
        if cfg.is_markdown {
            for part in title.split('\n') {
                lines.push(format!("**{part}**"));
            }
            lines.push(String::new());
        } else {
            lines.push(render_title(title, cfg, widths, ruler)?);
        }
    }
    if cfg.header {
        lines.push(render_header(py, cfg, widths, hrule, ruler)?);
    } else if cfg.border && matches!(cfg.hrules, HRule::All | HRule::Frame) {
        let mut top = build_hrule(
            cfg,
            widths,
            cfg.vrules,
            &cfg.chars.horizontal,
            &cfg.chars.top,
        )?;
        if cfg.effective_title.is_some() && matches!(cfg.vrules, VRule::All | VRule::Frame) {
            top = replace_junctions(&top, cfg)?;
        }
        lines.push(top);
    }
    Ok(())
}

fn render_title(
    title: &str,
    cfg: &TextConfig,
    widths: &[usize],
    ruler: &Ruler<'_, '_>,
) -> Found<String> {
    let mut lines = Vec::new();
    if cfg.border && matches!(cfg.vrules, VRule::All | VRule::Frame) {
        let top = build_hrule(
            cfg,
            widths,
            VRule::Frame,
            &cfg.chars.horizontal,
            &cfg.chars.top,
        )?;
        lines.push(top);
    }
    let endpoint = if cfg.border && matches!(cfg.vrules, VRule::All | VRule::Frame) {
        cfg.chars.opt_vertical.as_str()
    } else {
        " "
    };
    let sum_widths = widths.iter().try_fold(0usize, |acc, &n| {
        acc.checked_add(n)?
            .checked_add(cfg.lpad)?
            .checked_add(cfg.rpad)?
            .checked_add(1)
    });
    let target = sum_widths.ok_or(Stop::NotMine)?.saturating_sub(1);
    for part in title.split('\n') {
        let mut padded = String::with_capacity(cfg.lpad + part.len() + cfg.rpad);
        text::push_spaces(&mut padded, cfg.lpad);
        padded.push_str(part);
        text::push_spaces(&mut padded, cfg.rpad);
        let mut line = String::with_capacity(
            target
                .saturating_add(endpoint.len().saturating_mul(2))
                .min(4 << 20),
        );
        line.push_str(endpoint);
        ruler.justify_into(&mut line, &padded, target, Align::Center)?;
        line.push_str(endpoint);
        lines.push(line);
    }
    Ok(lines.join("\n"))
}

fn render_header(
    py: Python<'_>,
    cfg: &TextConfig,
    widths: &[usize],
    hrule: &str,
    ruler: &mut Ruler<'_, '_>,
) -> Found<String> {
    let mut bits = Vec::new();
    if cfg.border {
        if matches!(cfg.hrules, HRule::All | HRule::Frame) {
            let mut top = build_hrule(
                cfg,
                widths,
                cfg.vrules,
                &cfg.chars.horizontal,
                &cfg.chars.top,
            )?;
            if cfg.options_title.is_some() && matches!(cfg.vrules, VRule::All | VRule::Frame) {
                top = replace_junctions(&top, cfg)?;
            }
            bits.push(top);
            bits.push("\n".to_owned());
        }
        bits.push(if matches!(cfg.vrules, VRule::All | VRule::Frame) {
            cfg.chars.opt_vertical.clone()
        } else {
            " ".to_owned()
        });
    }
    if cfg.field_names.is_empty() {
        bits.push(if matches!(cfg.vrules, VRule::All | VRule::Frame) {
            cfg.chars.opt_vertical.clone()
        } else {
            " ".to_owned()
        });
    }
    push_header_cells(py, &mut bits, cfg, widths, ruler)?;
    finalize_header_bits(&mut bits, cfg, widths, hrule)?;
    Ok(bits.concat())
}

fn push_header_cells(
    py: Python<'_>,
    bits: &mut Vec<String>,
    cfg: &TextConfig,
    widths: &[usize],
    ruler: &mut Ruler<'_, '_>,
) -> Found<()> {
    for (idx, (field, &width)) in cfg.field_names.iter().zip(widths).enumerate() {
        if !*cfg.selected.get(idx).unwrap_or(&true) {
            continue;
        }
        let mut name = text::apply_header_style(py, field, cfg.header_style)?;
        if ruler.line_width(&name)? > width {
            name = text::slice_prefix(&name, width).to_owned();
        }
        let align = cfg.align.get(idx).copied().ok_or(Stop::NotMine)?;
        let mut cell =
            String::with_capacity(width.saturating_add(cfg.lpad + cfg.rpad).min(4 << 20));
        text::push_spaces(&mut cell, cfg.lpad);
        ruler.justify_into(&mut cell, &name, width, align)?;
        text::push_spaces(&mut cell, cfg.rpad);
        bits.push(cell);
        if cfg.border || cfg.preserve_internal_border {
            bits.push(if cfg.vrules == VRule::All {
                cfg.chars.opt_vertical.clone()
            } else {
                " ".to_owned()
            });
        }
    }
    Ok(())
}

fn finalize_header_bits(
    bits: &mut Vec<String>,
    cfg: &TextConfig,
    widths: &[usize],
    hrule: &str,
) -> Found<()> {
    if !cfg.border && cfg.preserve_internal_border {
        bits.pop().ok_or(Stop::NotMine)?;
        bits.push(" ".to_owned());
    }
    if cfg.border && cfg.vrules == VRule::Frame {
        bits.pop().ok_or(Stop::NotMine)?;
        bits.push(cfg.chars.opt_vertical.clone());
    }
    if (cfg.border || cfg.preserve_internal_border) && cfg.hrules != HRule::None {
        bits.push("\n".to_owned());
        if let Some(hdr_ch) = &cfg.chars.header_horizontal {
            bits.push(build_hrule(
                cfg,
                widths,
                cfg.vrules,
                hdr_ch,
                &cfg.chars.mid,
            )?);
        } else {
            bits.push(hrule.to_owned());
        }
    }
    Ok(())
}

fn assemble_output(
    prefix: &[String],
    body: Option<&str>,
    cfg: &TextConfig,
    bottom_hrule: &str,
) -> (String, bool) {
    let mut parts: Vec<&str> = prefix.iter().map(String::as_str).collect();
    if let Some(body_str) = body {
        parts.push(body_str);
    }
    if cfg.border && cfg.hrules == HRule::Frame {
        parts.push(bottom_hrule);
    }
    if parts.is_empty() {
        return (String::new(), false);
    }
    let total_len = parts
        .iter()
        .map(|part| part.len())
        .fold(parts.len(), usize::saturating_add);
    let mut out = String::with_capacity(total_len.min(16 << 20));
    for (idx, part) in parts.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(part);
    }
    (out, true)
}

fn apply_orgmode(text_out: &str, cfg: &TextConfig) -> Found<String> {
    let left_len = cfg.chars.self_left_junction.chars().count();
    let right_len = cfg.chars.self_right_junction.chars().count();
    let mut out = String::with_capacity(text_out.len());
    for (idx, line) in text_out.split('\n').enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let middle = text::slice_trim(line, left_len, right_len).ok_or(Stop::NotMine)?;
        out.push('|');
        out.push_str(middle);
        out.push('|');
    }
    Ok(out)
}
