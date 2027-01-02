//! Column width calculation matching `PrettyTable._compute_widths`.

use crate::format::Grid;
use crate::ruler::Ruler;
use crate::stop::{Found, Stop, Watch};
use crate::text;
use crate::types::{Align, TextConfig, VRule};

/// Maximum column width accepted before scaling precision could diverge from Python.
const SAFE_FLOAT_INT: u64 = 1 << 50;

/// Computes column widths identically to `PrettyTable._compute_widths`.
pub fn compute_widths(
    grid: &Grid,
    cfg: &TextConfig,
    ruler: &mut Ruler<'_, '_>,
) -> Found<Vec<usize>> {
    let ncols = cfg.field_names.len();
    let mut widths = vec![0usize; ncols];
    if cfg.header && cfg.use_header_width {
        for (idx, field) in cfg.field_names.iter().enumerate() {
            if let Some(slot) = widths.get_mut(idx) {
                *slot = ruler.block_width(field)?;
            }
        }
    }
    let mut watch = Watch::default();
    for row_idx in 0..grid.nrows {
        watch.step()?;
        let row = grid.row(row_idx).ok_or(Stop::NotMine)?;
        for (col, raw_value) in row.iter().enumerate() {
            watch.step()?;
            let value = text::replace_none(raw_value, cfg.none_fmt.get(col));
            let cell_width = ruler.block_width(value)?;
            update_col_width(&mut widths, col, cell_width, cfg)?;
        }
    }
    let per_col_padding = cfg.lpad.checked_add(cfg.rpad).ok_or(Stop::NotMine)?;
    let mut final_widths = widths.clone();
    if let Some(max_table_width) = cfg.max_table_width {
        let table_width = compute_table_width(&final_widths, cfg, per_col_padding)?;
        if table_width > max_table_width {
            final_widths = shrink_widths(&widths, max_table_width, table_width, per_col_padding)?;
        }
    }
    if (cfg.min_table_width.is_some() || cfg.options_title.is_some())
        && let Some(grown) = grow_widths(&widths, cfg, per_col_padding, ruler)?
    {
        final_widths = grown;
    }
    Ok(final_widths)
}

fn update_col_width(
    widths: &mut [usize],
    col: usize,
    cell_width: usize,
    cfg: &TextConfig,
) -> Found<()> {
    let slot = widths.get_mut(col).ok_or(Stop::NotMine)?;
    let capped = match cfg.max_width.get(col).copied().flatten() {
        Some(limit) => cell_width.min(limit),
        None => cell_width,
    };
    *slot = (*slot).max(capped);
    if let Some(min_w) = cfg.min_width.get(col).copied().flatten() {
        *slot = (*slot).max(min_w);
    }
    if cfg.is_markdown {
        let align = cfg.align.get(col).copied().ok_or(Stop::NotMine)?;
        let md_min = match align {
            Align::Left | Align::Right => 1,
            Align::Center => 3,
        };
        *slot = (*slot).max(md_min);
    }
    Ok(())
}

fn compute_table_width(widths: &[usize], cfg: &TextConfig, per_col_padding: usize) -> Found<usize> {
    let mut table_width: usize = match cfg.vrules {
        VRule::Frame => 2,
        VRule::All => 1,
        VRule::None => 0,
    };
    for (idx, &w) in widths.iter().enumerate() {
        if *cfg.selected.get(idx).unwrap_or(&true) {
            table_width = table_width
                .checked_add(w)
                .and_then(|v| v.checked_add(per_col_padding))
                .and_then(|v| v.checked_add(1))
                .ok_or(Stop::NotMine)?;
        }
    }
    Ok(table_width)
}

fn shrink_widths(
    widths: &[usize],
    max_table_width: usize,
    table_width: usize,
    per_col_padding: usize,
) -> Found<Vec<usize>> {
    let ncols = i64::try_from(widths.len()).map_err(|_| Stop::NotMine)?;
    let pad = i64::try_from(per_col_padding).map_err(|_| Stop::NotMine)?;
    let markup = pad
        .checked_mul(ncols)
        .and_then(|v| v.checked_add(ncols))
        .and_then(|v| v.checked_sub(1))
        .ok_or(Stop::NotMine)?;
    let max_tw = i64::try_from(max_table_width).map_err(|_| Stop::NotMine)?;
    let cur_tw = i64::try_from(table_width).map_err(|_| Stop::NotMine)?;
    let denom = cur_tw.checked_sub(markup).ok_or(Stop::NotMine)?;
    if denom == 0 {
        return Err(Stop::NotMine);
    }
    let numer = max_tw.checked_sub(markup).ok_or(Stop::NotMine)?;
    let scale = (numer as f64) / (denom as f64);
    let mut shrunk = Vec::with_capacity(widths.len());
    for &w in widths {
        if w as u64 > SAFE_FLOAT_INT {
            return Err(Stop::NotMine);
        }
        let scaled = (w as f64) * scale;
        let next = if scaled <= 1.0 { 1 } else { scaled as usize };
        shrunk.push(next.max(1));
    }
    Ok(shrunk)
}

fn min_content_width(
    widths: &[usize],
    cfg: &TextConfig,
    per_col_padding: usize,
    ruler: &mut Ruler<'_, '_>,
) -> Found<Option<usize>> {
    let title_width = match &cfg.options_title {
        Some(title) => {
            let mut tw = ruler
                .block_width(title)?
                .checked_add(per_col_padding)
                .ok_or(Stop::NotMine)?;
            if matches!(cfg.vrules, VRule::Frame | VRule::All) {
                tw = tw.checked_add(2).ok_or(Stop::NotMine)?;
            }
            tw
        }
        None => 0,
    };
    let target = title_width.max(cfg.min_table_width.unwrap_or(0));
    let borders = if cfg.border {
        widths.len().checked_add(1).ok_or(Stop::NotMine)?
    } else if cfg.preserve_internal_border {
        widths.len()
    } else {
        0
    };
    let overhead = per_col_padding
        .checked_mul(widths.len())
        .and_then(|v| v.checked_add(borders))
        .ok_or(Stop::NotMine)?;
    Ok(target.checked_sub(overhead))
}

fn grow_widths(
    widths: &[usize],
    cfg: &TextConfig,
    per_col_padding: usize,
    ruler: &mut Ruler<'_, '_>,
) -> Found<Option<Vec<usize>>> {
    let Some(min_width) = min_content_width(widths, cfg, per_col_padding, ruler)? else {
        return Ok(None);
    };
    let sum_widths: usize = widths
        .iter()
        .try_fold(0usize, |acc, &w| acc.checked_add(w))
        .ok_or(Stop::NotMine)?;
    let content_width = if sum_widths == 0 { 1 } else { sum_widths };
    if content_width >= min_width {
        return Ok(None);
    }
    if min_width as u64 > SAFE_FLOAT_INT || content_width as u64 > SAFE_FLOAT_INT {
        return Err(Stop::NotMine);
    }
    let scale = (min_width as f64) / (content_width as f64);
    let mut grown = Vec::with_capacity(widths.len());
    for &w in widths {
        if w as u64 > SAFE_FLOAT_INT {
            return Err(Stop::NotMine);
        }
        grown.push(((w as f64) * scale) as usize);
    }
    let grown_sum = grown
        .iter()
        .copied()
        .try_fold(0usize, usize::checked_add)
        .ok_or(Stop::NotMine)?;
    if grown_sum < min_width {
        let last = grown.last_mut().ok_or(Stop::NotMine)?;
        *last = last
            .checked_add(min_width - grown_sum)
            .ok_or(Stop::NotMine)?;
    }
    Ok(Some(grown))
}
