//! Ordinary `<c>` cell element parsing into plain Rust data.

use super::cell_sub::{parse_formula_elem, parse_inline_str, parse_v_elem};
use super::cell_val::{CellChildren, CellVal, DataType, resolve_cell_value};
use super::row::{RowConfig, RowData};
use super::value::{is_ascii_digits, parse_coord, parse_u32_9};
use super::xml::{
    ScanErr, TagPart, TextRef, match_prefixed_tag, next_in_tag, next_tag, read_attr_pair,
    scan_close_tag, scan_raw_name,
};

/// Parsed ordinary cell ready for Phase 2 Python construction.
#[derive(Clone, Copy, Debug)]
pub struct CellData {
    pub row: i64,
    pub col: i64,
    pub style_id: u32,
    pub data_type: DataType,
    pub val: CellVal,
    pub coord_raw: Option<TextRef>,
}

struct CellAttrs {
    coord: Option<(u32, u32)>,
    coord_raw: Option<TextRef>,
    style_id: u32,
    data_type: DataType,
}

/// Parses one ordinary `<c ...>...</c>` element starting after `<{prefix}c`.
pub fn parse_cell(
    bytes: &[u8],
    pos: usize,
    cfg: &RowConfig<'_>,
    row_index: i64,
    col_counter: &mut i64,
    out: &mut RowData,
) -> Result<usize, ScanErr> {
    let (attrs, self_closing, pos) = parse_cell_attrs(bytes, pos, out)?;
    if let Some(limit) = cfg.styles_len
        && (attrs.style_id as usize) >= limit
    {
        return Err(ScanErr::Decline);
    }
    let (row, col) = resolve_coord(attrs.coord, row_index, col_counter)?;
    if self_closing {
        out.cells.push(CellData {
            row,
            col,
            style_id: attrs.style_id,
            data_type: attrs.data_type,
            val: CellVal::None,
            coord_raw: attrs.coord_raw,
        });
        return Ok(pos);
    }
    let (children, end_pos) = parse_cell_children(bytes, pos, cfg, out)?;
    let (data_type, val) = resolve_cell_value(
        bytes,
        &out.arena,
        cfg,
        attrs.data_type,
        attrs.style_id,
        &children,
    )?;
    out.cells.push(CellData {
        row,
        col,
        style_id: attrs.style_id,
        data_type,
        val,
        coord_raw: attrs.coord_raw,
    });
    Ok(end_pos)
}

fn parse_cell_children(
    bytes: &[u8],
    mut pos: usize,
    cfg: &RowConfig<'_>,
    out: &mut RowData,
) -> Result<(CellChildren, usize), ScanErr> {
    let mut children = CellChildren::default();
    loop {
        let (at, is_end) = next_tag(bytes, pos)?;
        pos = at;
        if is_end {
            pos = scan_close_tag(bytes, pos, cfg.main_prefix, b"c")?;
            return Ok((children, pos));
        }
        let (tag_name, after_name) = scan_raw_name(bytes, pos + 1)?;
        let local = match_prefixed_tag(tag_name, cfg.main_prefix).ok_or(ScanErr::Decline)?;
        pos = parse_cell_child(bytes, after_name, local, cfg, out, &mut children)?;
    }
}

fn parse_cell_child(
    bytes: &[u8],
    after_name: usize,
    local: &[u8],
    cfg: &RowConfig<'_>,
    out: &mut RowData,
    children: &mut CellChildren,
) -> Result<usize, ScanErr> {
    match local {
        b"v" => {
            if children.has_v {
                return Err(ScanErr::Decline);
            }
            children.has_v = true;
            let (txt, next) = parse_v_elem(bytes, after_name, cfg.main_prefix, &mut out.arena)?;
            if !txt.is_empty() {
                children.v_text = Some(txt);
            }
            Ok(next)
        }
        b"f" => {
            if children.formula.is_some() {
                return Err(ScanErr::Decline);
            }
            let (rf, next) = parse_formula_elem(bytes, after_name, cfg.main_prefix, out)?;
            children.formula = Some(rf);
            Ok(next)
        }
        b"is" => {
            if children.has_is || cfg.rich_text {
                return Err(ScanErr::Decline);
            }
            children.has_is = true;
            let (txt, next) = parse_inline_str(bytes, after_name, cfg.main_prefix, &mut out.arena)?;
            children.is_text = txt;
            Ok(next)
        }
        _ => Err(ScanErr::Decline),
    }
}

fn resolve_coord(
    coord: Option<(u32, u32)>,
    row_index: i64,
    col_counter: &mut i64,
) -> Result<(i64, i64), ScanErr> {
    if let Some((r, c)) = coord {
        let col = i64::from(c);
        *col_counter = col;
        Ok((i64::from(r), col))
    } else {
        let next = col_counter.checked_add(1).ok_or(ScanErr::Decline)?;
        *col_counter = next;
        Ok((row_index, next))
    }
}

fn parse_cell_attrs(
    bytes: &[u8],
    mut pos: usize,
    out: &mut RowData,
) -> Result<(CellAttrs, bool, usize), ScanErr> {
    let mut attrs = CellAttrs {
        coord: None,
        coord_raw: None,
        style_id: 0,
        data_type: DataType::N,
    };
    let mut seen: u8 = 0;

    loop {
        match next_in_tag(bytes, pos)? {
            TagPart::Open(end) => return Ok((attrs, false, end)),
            TagPart::Closed(end) => return Ok((attrs, true, end)),
            TagPart::Attribute(at) => {
                pos = at;
                let (name, val_ref, next_pos) = read_attr_pair(bytes, pos, &mut out.arena)?;
                let val_bytes = val_ref
                    .resolve_bytes(bytes, &out.arena)
                    .ok_or(ScanErr::Decline)?;
                apply_cell_attr(name, val_ref, val_bytes, &mut attrs, &mut seen)?;
                pos = next_pos;
            }
        }
    }
}

fn apply_cell_attr(
    name: &[u8],
    val_ref: TextRef,
    val_bytes: &[u8],
    attrs: &mut CellAttrs,
    seen: &mut u8,
) -> Result<(), ScanErr> {
    let bit = match name {
        b"r" => 1u8 << 0,
        b"s" => 1u8 << 1,
        b"t" => 1u8 << 2,
        b"cm" => 1u8 << 3,
        b"vm" => 1u8 << 4,
        b"ph" => 1u8 << 5,
        _ => return Err(ScanErr::Decline),
    };
    if (*seen & bit) != 0 {
        return Err(ScanErr::Decline);
    }
    *seen |= bit;
    match name {
        b"r" => {
            attrs.coord = Some(parse_coord(val_bytes).ok_or(ScanErr::Decline)?);
            attrs.coord_raw = Some(val_ref);
        }
        b"s" => attrs.style_id = parse_u32_9(val_bytes).ok_or(ScanErr::Decline)?,
        b"t" => attrs.data_type = parse_data_type(val_bytes).ok_or(ScanErr::Decline)?,
        _ if is_ascii_digits(val_bytes) => {}
        _ => return Err(ScanErr::Decline),
    }
    Ok(())
}

fn parse_data_type(bytes: &[u8]) -> Option<DataType> {
    match bytes {
        b"n" => Some(DataType::N),
        b"s" => Some(DataType::S),
        b"b" => Some(DataType::B),
        b"str" => Some(DataType::Str),
        b"d" => Some(DataType::D),
        b"e" => Some(DataType::E),
        b"inlineStr" => Some(DataType::InlineStr),
        _ => None,
    }
}
