//! Parsing of `<f>`, `<is>`, `<v>`, and `<t>` child elements.

use super::cell_val::RawFormula;
use super::row::{AttrPair, RowData};
use super::xml::{
    ScanErr, TagPart, TextRef, end_of_plain_tag, match_prefixed_tag, next_in_tag, next_tag,
    read_attr_pair, scan_close_tag, scan_raw_name, scan_text, skip_ordinary_ws,
};

/// Parses an ordinary `<v>` element (no attributes).
pub fn parse_v_elem(
    bytes: &[u8],
    pos: usize,
    prefix: &str,
    arena: &mut String,
) -> Result<(TextRef, usize), ScanErr> {
    match end_of_plain_tag(bytes, pos)? {
        TagPart::Open(start) => {
            let (text, after) = scan_text(bytes, start, arena)?;
            Ok((text, scan_close_tag(bytes, after, prefix, b"v")?))
        }
        TagPart::Closed(end) | TagPart::Attribute(end) => Ok((TextRef::Empty, end)),
    }
}

/// Parses an ordinary `<f>` element and records its attributes into `out.formula_attrs`.
pub fn parse_formula_elem(
    bytes: &[u8],
    pos: usize,
    prefix: &str,
    out: &mut RowData,
) -> Result<(RawFormula, usize), ScanErr> {
    let attr_start = out.formula_attrs.len();
    let (self_closing, after_tag) = parse_formula_attrs(bytes, pos, attr_start, out)?;
    let (text, end_pos) = if self_closing {
        (TextRef::Empty, after_tag)
    } else {
        let (txt, after_txt) = scan_text(bytes, after_tag, &mut out.arena)?;
        let end = scan_close_tag(bytes, after_txt, prefix, b"f")?;
        (txt, end)
    };
    let attr_len = out.formula_attrs.len() - attr_start;
    let simple = is_simple_formula(bytes, &out.arena, &out.formula_attrs, attr_start, attr_len);
    Ok((
        RawFormula {
            text,
            attr_start,
            attr_len,
            simple,
        },
        end_pos,
    ))
}

fn parse_formula_attrs(
    bytes: &[u8],
    mut pos: usize,
    attr_start: usize,
    out: &mut RowData,
) -> Result<(bool, usize), ScanErr> {
    loop {
        match next_in_tag(bytes, pos)? {
            TagPart::Open(end) => return Ok((false, end)),
            TagPart::Closed(end) => return Ok((true, end)),
            TagPart::Attribute(at) => {
                pos = at;
                let name_start = pos;
                let (name, val_ref, next_pos) = read_attr_pair(bytes, pos, &mut out.arena)?;
                if name.contains(&b':') || name == b"xmlns" {
                    return Err(ScanErr::Decline);
                }
                let existing = out.formula_attrs.get(attr_start..).unwrap_or(&[]);
                if existing
                    .iter()
                    .any(|a| a.key.resolve_bytes(bytes, &out.arena) == Some(name))
                {
                    return Err(ScanErr::Decline);
                }
                out.formula_attrs.push(AttrPair {
                    key: TextRef::Slice(name_start, name_start + name.len()),
                    val: val_ref,
                });
                pos = next_pos;
            }
        }
    }
}

fn is_simple_formula(
    bytes: &[u8],
    arena: &str,
    attrs: &[AttrPair],
    start: usize,
    len: usize,
) -> bool {
    if len == 0 {
        return true;
    }
    if len != 1 {
        return false;
    }
    let Some(attr) = attrs.get(start) else {
        return false;
    };
    attr.key.resolve_bytes(bytes, arena) == Some(b"t")
        && attr.val.resolve_bytes(bytes, arena) == Some(b"normal")
}

/// Parses an ordinary `<t>` element allowing only an optional `xml:space` attribute.
pub fn parse_t_elem(
    bytes: &[u8],
    mut pos: usize,
    prefix: &str,
    arena: &mut String,
) -> Result<(TextRef, usize), ScanErr> {
    let mut seen_space = false;
    let pos = loop {
        match next_in_tag(bytes, pos)? {
            TagPart::Open(end) => break end,
            TagPart::Closed(end) => return Ok((TextRef::Empty, end)),
            TagPart::Attribute(at) => {
                let (name, _, next_pos) = read_attr_pair(bytes, at, arena)?;
                if seen_space || name != b"xml:space" {
                    return Err(ScanErr::Decline);
                }
                seen_space = true;
                pos = next_pos;
            }
        }
    };
    let (txt, after_txt) = scan_text(bytes, pos, arena)?;
    let end = scan_close_tag(bytes, after_txt, prefix, b"t")?;
    Ok((txt, end))
}

/// Parses an ordinary `<is>` element containing nothing or one `<t>`.
pub fn parse_inline_str(
    bytes: &[u8],
    pos: usize,
    prefix: &str,
    arena: &mut String,
) -> Result<(TextRef, usize), ScanErr> {
    let pos = match end_of_plain_tag(bytes, pos)? {
        TagPart::Open(start) => start,
        TagPart::Closed(end) | TagPart::Attribute(end) => return Ok((TextRef::Empty, end)),
    };
    let (pos, is_end) = next_tag(bytes, pos)?;
    if is_end {
        let end = scan_close_tag(bytes, pos, prefix, b"is")?;
        return Ok((TextRef::Empty, end));
    }
    let (tag_name, after_name) = scan_raw_name(bytes, pos + 1)?;
    if match_prefixed_tag(tag_name, prefix) != Some(b"t") {
        return Err(ScanErr::Decline);
    }
    let (txt, after_t) = parse_t_elem(bytes, after_name, prefix, arena)?;
    let end = scan_close_tag(bytes, skip_ordinary_ws(bytes, after_t), prefix, b"is")?;
    Ok((txt, end))
}
