//! Ordinary `<row>` parsing into reusable plain Rust structures.

use std::collections::{HashMap, HashSet};

use super::cell::{CellData, parse_cell};
use super::date::EpochKind;
use super::value::parse_row_num;
use super::xml::{
    ScanErr, TagPart, TextRef, match_prefixed_tag, next_in_tag, next_tag, read_attr_pair,
    scan_close_tag, scan_raw_name, validate_ordinary_utf8,
};

/// Attribute name/value pair stored as `TextRef`s.
#[derive(Clone, Copy, Debug)]
pub struct AttrPair {
    pub key: TextRef,
    pub val: TextRef,
}

/// Reusable plain-Rust representation of one parsed worksheet row.
#[derive(Debug, Default)]
pub struct RowData {
    pub row_index: i64,
    pub end_col: i64,
    pub has_row_dim: bool,
    pub row_attrs: Vec<AttrPair>,
    pub cells: Vec<CellData>,
    pub formula_attrs: Vec<AttrPair>,
    pub arena: String,
}

impl RowData {
    /// Clears all row fields while retaining allocated capacities.
    pub fn clear(&mut self) {
        self.row_index = 0;
        self.end_col = 0;
        self.has_row_dim = false;
        self.row_attrs.clear();
        self.cells.clear();
        self.formula_attrs.clear();
        self.arena.clear();
    }
}

/// Read-only sheet settings needed during Phase 1 row parsing.
pub struct RowConfig<'a> {
    pub main_prefix: &'a str,
    pub namespaces: &'a HashMap<String, String>,
    pub data_only: bool,
    pub rich_text: bool,
    pub epoch: EpochKind,
    pub date_formats: &'a HashSet<u32>,
    pub timedelta_formats: &'a HashSet<u32>,
    pub shared_strings_len: usize,
    pub styles_len: Option<usize>,
    pub row_counter: i64,
}

/// Parses one complete ordinary `<row>` starting at byte 0 of `bytes`.
/// Returns the byte length consumed on success.
pub fn parse_ordinary_row(
    bytes: &[u8],
    cfg: &RowConfig<'_>,
    out: &mut RowData,
) -> Result<usize, ScanErr> {
    out.clear();
    if bytes.first() != Some(&b'<') {
        return Err(if bytes.is_empty() {
            ScanErr::NeedMore
        } else {
            ScanErr::Decline
        });
    }
    let (tag_name, after_name) = scan_raw_name(bytes, 1)?;
    if match_prefixed_tag(tag_name, cfg.main_prefix) != Some(b"row") {
        return Err(ScanErr::Decline);
    }
    let (explicit_r, self_closing, pos) = parse_row_attrs(bytes, after_name, cfg, out)?;
    let row_index = match explicit_r {
        Some(r) => i64::from(r),
        None => cfg.row_counter.checked_add(1).ok_or(ScanErr::Decline)?,
    };
    out.row_index = row_index;
    let mut col_counter: i64 = 0;
    let end_pos = if self_closing {
        pos
    } else {
        parse_row_children(bytes, pos, cfg, row_index, &mut col_counter, out)?
    };
    let row_slice = bytes.get(..end_pos).ok_or(ScanErr::Decline)?;
    if validate_ordinary_utf8(row_slice).is_none() {
        return Err(ScanErr::Decline);
    }
    out.end_col = col_counter;
    Ok(end_pos)
}

fn parse_row_children(
    bytes: &[u8],
    mut pos: usize,
    cfg: &RowConfig<'_>,
    row_index: i64,
    col_counter: &mut i64,
    out: &mut RowData,
) -> Result<usize, ScanErr> {
    loop {
        let (at, is_end) = next_tag(bytes, pos)?;
        pos = at;
        if is_end {
            return scan_close_tag(bytes, pos, cfg.main_prefix, b"row");
        }
        let (child_name, after_child) = scan_raw_name(bytes, pos + 1)?;
        if match_prefixed_tag(child_name, cfg.main_prefix) != Some(b"c") {
            return Err(ScanErr::Decline);
        }
        pos = parse_cell(bytes, after_child, cfg, row_index, col_counter, out)?;
    }
}

fn parse_row_attrs(
    bytes: &[u8],
    mut pos: usize,
    cfg: &RowConfig<'_>,
    out: &mut RowData,
) -> Result<(Option<u32>, bool, usize), ScanErr> {
    let mut explicit_r: Option<u32> = None;

    loop {
        match next_in_tag(bytes, pos)? {
            TagPart::Open(end) => return Ok((explicit_r, false, end)),
            TagPart::Closed(end) => return Ok((explicit_r, true, end)),
            TagPart::Attribute(at) => {
                pos = at;
                pos = read_row_attr(bytes, pos, cfg, out, &mut explicit_r)?;
            }
        }
    }
}

fn read_row_attr(
    bytes: &[u8],
    pos: usize,
    cfg: &RowConfig<'_>,
    out: &mut RowData,
    explicit_r: &mut Option<u32>,
) -> Result<usize, ScanErr> {
    let (name, val_ref, next_pos) = read_attr_pair(bytes, pos, &mut out.arena)?;
    let key_ref = resolve_row_attr_key(name, pos, pos + name.len(), cfg, out)?;
    let key_bytes = key_ref
        .resolve_bytes(bytes, &out.arena)
        .ok_or(ScanErr::Decline)?;
    if out
        .row_attrs
        .iter()
        .any(|a| a.key.resolve_bytes(bytes, &out.arena) == Some(key_bytes))
    {
        return Err(ScanErr::Decline);
    }
    if name == b"r" {
        let val_bytes = val_ref
            .resolve_bytes(bytes, &out.arena)
            .ok_or(ScanErr::Decline)?;
        *explicit_r = Some(parse_row_num(val_bytes).ok_or(ScanErr::Decline)?);
    } else if !name.contains(&b':') && name != b"spans" {
        out.has_row_dim = true;
    }
    out.row_attrs.push(AttrPair {
        key: key_ref,
        val: val_ref,
    });
    Ok(next_pos)
}

fn resolve_row_attr_key(
    name: &[u8],
    start: usize,
    end: usize,
    cfg: &RowConfig<'_>,
    out: &mut RowData,
) -> Result<TextRef, ScanErr> {
    if name == b"xmlns" {
        return Err(ScanErr::Decline);
    }
    let Some(colon) = name.iter().position(|&b| b == b':') else {
        return Ok(TextRef::Slice(start, end));
    };
    let pfx = name.get(..colon).ok_or(ScanErr::Decline)?;
    let local = name.get(colon + 1..).ok_or(ScanErr::Decline)?;
    if pfx == b"xml" || pfx == b"xmlns" {
        return Err(ScanErr::Decline);
    }
    let pfx_str = std::str::from_utf8(pfx).map_err(|_| ScanErr::Decline)?;
    let local_str = std::str::from_utf8(local).map_err(|_| ScanErr::Decline)?;
    let uri = cfg.namespaces.get(pfx_str).ok_or(ScanErr::Decline)?;
    let a_start = out.arena.len();
    out.arena.push('{');
    out.arena.push_str(uri);
    out.arena.push('}');
    out.arena.push_str(local_str);
    Ok(TextRef::Arena(a_start, out.arena.len()))
}
