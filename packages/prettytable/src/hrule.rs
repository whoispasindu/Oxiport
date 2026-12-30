//! Builds horizontal rules and junction replacements for plain-text tables.

use crate::stop::{Found, Stop};
use crate::text;
use crate::types::{Align, Junctions, TextConfig, VRule};

/// Builds a horizontal rule matching `PrettyTable._stringify_hrule`.
pub fn build_hrule(
    cfg: &TextConfig,
    widths: &[usize],
    vrules: VRule,
    hchar: &str,
    junc: &Junctions,
) -> Found<String> {
    if !cfg.border && !cfg.preserve_internal_border {
        return Ok(String::new());
    }
    let mut bits = Vec::with_capacity(widths.len().saturating_mul(2).saturating_add(2));
    bits.push(if matches!(vrules, VRule::All | VRule::Frame) {
        junc.left.clone()
    } else {
        hchar.to_owned()
    });
    if cfg.field_names.is_empty() {
        bits.push(junc.right.clone());
        return Ok(bits.concat());
    }
    push_hrule_segments(&mut bits, cfg, widths, vrules, hchar, junc)?;
    if matches!(vrules, VRule::All | VRule::Frame) {
        bits.pop();
        bits.push(junc.right.clone());
    }
    if cfg.preserve_internal_border && !cfg.border {
        if bits.len() <= 2 {
            return Ok(String::new());
        }
        if let Some(slice) = bits.get(1..bits.len() - 1) {
            return Ok(slice.concat());
        }
        return Ok(String::new());
    }
    Ok(bits.concat())
}

/// Replaces outer junction characters on a rule below a table title.
pub fn replace_junctions(rule: &str, cfg: &TextConfig) -> Found<String> {
    let left_len = cfg.chars.self_left_junction.chars().count();
    let right_len = cfg.chars.self_right_junction.chars().count();
    let middle = text::slice_trim(rule, left_len, right_len).ok_or(Stop::NotMine)?;
    Ok(format!(
        "{}{middle}{}",
        cfg.chars.self_left_junction, cfg.chars.self_right_junction
    ))
}

fn push_hrule_segments(
    bits: &mut Vec<String>,
    cfg: &TextConfig,
    widths: &[usize],
    vrules: VRule,
    hchar: &str,
    junc: &Junctions,
) -> Found<()> {
    let pad = cfg.lpad.checked_add(cfg.rpad).ok_or(Stop::NotMine)?;
    for (idx, &width) in widths.iter().enumerate() {
        if !*cfg.selected.get(idx).unwrap_or(&true) {
            continue;
        }
        let span = width.checked_add(pad).ok_or(Stop::NotMine)?;
        let mut line = hchar.repeat(span);
        if let Some(align_ch) = &cfg.chars.self_horizontal_align {
            let align = cfg.align.get(idx).copied().ok_or(Stop::NotMine)?;
            if matches!(align, Align::Left | Align::Center) {
                line = format!(" {align_ch}{}", text::slice_from(&line, 2));
            }
            if matches!(align, Align::Center | Align::Right) {
                line = format!("{}{align_ch} ", text::slice_drop_last(&line, 2));
            }
        }
        bits.push(line);
        bits.push(if vrules == VRule::All {
            junc.mid.clone()
        } else {
            hchar.to_owned()
        });
    }
    Ok(())
}
