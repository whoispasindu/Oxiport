//! Ordinary `<si>` shared string element parsing.

use super::cell_sub::parse_t_elem;
use super::xml::{
    ScanErr, TagPart, TextRef, end_of_plain_tag, match_prefixed_tag, next_tag, scan_close_tag,
    scan_raw_name, skip_ordinary_ws, validate_ordinary_utf8,
};

/// Result of parsing an ordinary `<si>` element.
#[derive(Clone, Copy, Debug)]
pub enum SiResult {
    Empty,
    Direct(TextRef),
    Runs,
}

/// Parses one ordinary `<si>` starting at byte 0 of `bytes`.
pub fn parse_ordinary_si(
    bytes: &[u8],
    prefix: &str,
    arena: &mut String,
    runs_buf: &mut String,
) -> Result<(SiResult, usize), ScanErr> {
    arena.clear();
    runs_buf.clear();
    if bytes.first() != Some(&b'<') {
        return Err(if bytes.is_empty() {
            ScanErr::NeedMore
        } else {
            ScanErr::Decline
        });
    }
    let (tag_name, after_name) = scan_raw_name(bytes, 1)?;
    if match_prefixed_tag(tag_name, prefix) != Some(b"si") {
        return Err(ScanErr::Decline);
    }
    let (result, end) = match end_of_plain_tag(bytes, after_name)? {
        TagPart::Open(start) => parse_si_children(bytes, start, prefix, arena, runs_buf)?,
        TagPart::Closed(end) | TagPart::Attribute(end) => (SiResult::Empty, end),
    };
    validate_ordinary_utf8(bytes.get(..end).ok_or(ScanErr::Decline)?).ok_or(ScanErr::Decline)?;
    Ok((result, end))
}

fn parse_si_children(
    bytes: &[u8],
    mut pos: usize,
    prefix: &str,
    arena: &mut String,
    runs_buf: &mut String,
) -> Result<(SiResult, usize), ScanErr> {
    let mut result = SiResult::Empty;
    loop {
        let (at, is_end) = next_tag(bytes, pos)?;
        pos = at;
        if is_end {
            let end = scan_close_tag(bytes, pos, prefix, b"si")?;
            return Ok((result, end));
        }
        let (child_name, after_child) = scan_raw_name(bytes, pos + 1)?;
        let local = match_prefixed_tag(child_name, prefix).ok_or(ScanErr::Decline)?;
        match local {
            b"t" => {
                if !matches!(result, SiResult::Empty) {
                    return Err(ScanErr::Decline);
                }
                let (tr, next) = parse_t_elem(bytes, after_child, prefix, arena)?;
                result = SiResult::Direct(tr);
                pos = next;
            }
            b"r" => {
                if matches!(result, SiResult::Direct(_)) {
                    return Err(ScanErr::Decline);
                }
                pos = parse_run_elem(bytes, after_child, prefix, arena, runs_buf)?;
                result = SiResult::Runs;
            }
            _ => return Err(ScanErr::Decline),
        }
    }
}

fn parse_run_elem(
    bytes: &[u8],
    pos: usize,
    prefix: &str,
    arena: &mut String,
    runs_buf: &mut String,
) -> Result<usize, ScanErr> {
    let pos = match end_of_plain_tag(bytes, pos)? {
        TagPart::Open(start) => start,
        TagPart::Closed(end) | TagPart::Attribute(end) => return Ok(end),
    };
    let (pos, is_end) = next_tag(bytes, pos)?;
    if is_end {
        return scan_close_tag(bytes, pos, prefix, b"r");
    }
    let (child_name, after_child) = scan_raw_name(bytes, pos + 1)?;
    if match_prefixed_tag(child_name, prefix) != Some(b"t") {
        return Err(ScanErr::Decline);
    }
    let (tr, after_t) = parse_t_elem(bytes, after_child, prefix, arena)?;
    let txt_bytes = tr.resolve_bytes(bytes, arena).ok_or(ScanErr::Decline)?;
    let txt = std::str::from_utf8(txt_bytes).map_err(|_| ScanErr::Decline)?;
    runs_buf.push_str(txt);
    scan_close_tag(bytes, skip_ordinary_ws(bytes, after_t), prefix, b"r")
}
