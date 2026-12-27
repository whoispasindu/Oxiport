//! Ordinary XML tokenizing and UTF-8 validation.

use super::entity::decode_entity;

/// Main SpreadsheetML namespace URI.
pub const MAIN_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// Outcome when ordinary XML scanning cannot finish immediately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanErr {
    NeedMore,
    Decline,
}

/// Reference to text borrowed from the raw XML slice or stored in a reusable arena.
#[derive(Clone, Copy, Debug, Default)]
pub enum TextRef {
    #[default]
    Empty,
    Slice(usize, usize),
    Arena(usize, usize),
}

impl TextRef {
    /// Resolves this text reference to a `&str` given the validated row text and arena.
    pub fn resolve<'a>(self, raw: &'a str, arena: &'a str) -> Option<&'a str> {
        match self {
            Self::Empty => Some(""),
            Self::Slice(start, end) => raw.get(start..end),
            Self::Arena(start, end) => arena.get(start..end),
        }
    }

    /// Resolves this text reference to raw bytes before whole-element UTF-8 validation.
    pub fn resolve_bytes<'a>(self, raw: &'a [u8], arena: &'a str) -> Option<&'a [u8]> {
        match self {
            Self::Empty => Some(b""),
            Self::Slice(start, end) => raw.get(start..end),
            Self::Arena(start, end) => arena.as_bytes().get(start..end),
        }
    }

    /// Returns whether the referenced text is empty.
    pub fn is_empty(self) -> bool {
        match self {
            Self::Empty => true,
            Self::Slice(s, e) | Self::Arena(s, e) => s == e,
        }
    }
}

/// Returns whether `b` is ordinary XML whitespace (excluding carriage return).
pub fn is_ordinary_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n')
}

/// Returns whether `b` is XML 1.0 whitespace.
pub fn is_xml_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// Returns whether `b` can start an ordinary ASCII XML name.
pub fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

/// Returns whether `b` can continue an ordinary ASCII XML name.
pub fn is_name_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')
}

/// Advances past ordinary XML whitespace (` `, `\t`, `\n`).
pub fn skip_ordinary_ws(bytes: &[u8], mut pos: usize) -> usize {
    while matches!(bytes.get(pos), Some(&b) if is_ordinary_ws(b)) {
        pos += 1;
    }
    pos
}

/// What comes next inside a start tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagPart {
    Attribute(usize),
    Open(usize),
    Closed(usize),
}

/// Finds the next attribute or the end of a start tag.
pub fn next_in_tag(bytes: &[u8], pos: usize) -> Result<TagPart, ScanErr> {
    let at = skip_ordinary_ws(bytes, pos);
    match (bytes.get(at), bytes.get(at + 1)) {
        (None, _) | (Some(b'/'), None) => Err(ScanErr::NeedMore),
        (Some(b'>'), _) => Ok(TagPart::Open(at + 1)),
        (Some(b'/'), Some(b'>')) => Ok(TagPart::Closed(at + 2)),
        (Some(b'/'), _) => Err(ScanErr::Decline),
        _ if at > pos => Ok(TagPart::Attribute(at)),
        _ => Err(ScanErr::Decline),
    }
}

/// Finds the end of a start tag without attributes.
pub fn end_of_plain_tag(bytes: &[u8], pos: usize) -> Result<TagPart, ScanErr> {
    match next_in_tag(bytes, pos)? {
        TagPart::Attribute(_) => Err(ScanErr::Decline),
        end => Ok(end),
    }
}

/// Finds the next tag, with nothing but whitespace before it. Tells whether it is an end tag.
pub fn next_tag(bytes: &[u8], pos: usize) -> Result<(usize, bool), ScanErr> {
    let at = skip_ordinary_ws(bytes, pos);
    match (bytes.get(at), bytes.get(at + 1)) {
        (None, _) | (Some(b'<'), None) => Err(ScanErr::NeedMore),
        (Some(b'<'), Some(&next)) => Ok((at, next == b'/')),
        _ => Err(ScanErr::Decline),
    }
}

/// Validates strict UTF-8 and rejects `\r`, disallowed control characters, U+FFFE, and U+FFFF.
pub fn validate_ordinary_utf8(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes).ok()?;
    for (i, &b) in bytes.iter().enumerate() {
        if b < 0x20 && b != b'\t' && b != b'\n' {
            return None;
        }
        if b == 0xEF
            && bytes.get(i + 1) == Some(&0xBF)
            && matches!(bytes.get(i + 2), Some(&0xBE | &0xBF))
        {
            return None;
        }
    }
    Some(text)
}

/// Scans an ordinary ASCII tag or attribute name with at most one `:`.
pub fn scan_raw_name(bytes: &[u8], start: usize) -> Result<(&[u8], usize), ScanErr> {
    let mut pos = scan_name_part(bytes, start)?;
    if bytes.get(pos) == Some(&b':') {
        pos = scan_name_part(bytes, pos + 1)?;
        if bytes.get(pos) == Some(&b':') {
            return Err(ScanErr::Decline);
        }
    }
    if pos >= bytes.len() {
        return Err(ScanErr::NeedMore);
    }
    let name = bytes.get(start..pos).ok_or(ScanErr::Decline)?;
    Ok((name, pos))
}

fn scan_name_part(bytes: &[u8], start: usize) -> Result<usize, ScanErr> {
    let first = *bytes.get(start).ok_or(ScanErr::NeedMore)?;
    if !is_name_start(first) {
        return Err(ScanErr::Decline);
    }
    let mut pos = start + 1;
    while let Some(&b) = bytes.get(pos) {
        if is_name_char(b) {
            pos += 1;
        } else {
            return Ok(pos);
        }
    }
    Err(ScanErr::NeedMore)
}

/// Checks that `name` uses `prefix` and returns its local name.
pub fn match_prefixed_tag<'a>(name: &'a [u8], prefix: &str) -> Option<&'a [u8]> {
    if prefix.is_empty() {
        return (!name.contains(&b':')).then_some(name);
    }
    let rest = name.strip_prefix(prefix.as_bytes())?.strip_prefix(b":")?;
    (!rest.contains(&b':')).then_some(rest)
}

/// Scans a closing tag `</{prefix}{local}>` allowing ordinary whitespace before `>`.
pub fn scan_close_tag(
    bytes: &[u8],
    pos: usize,
    prefix: &str,
    local: &[u8],
) -> Result<usize, ScanErr> {
    let mut p = expect_bytes(bytes, pos, b"</")?;
    if !prefix.is_empty() {
        p = expect_bytes(bytes, p, prefix.as_bytes())?;
        p = expect_bytes(bytes, p, b":")?;
    }
    p = expect_bytes(bytes, p, local)?;
    p = skip_ordinary_ws(bytes, p);
    match bytes.get(p) {
        None => Err(ScanErr::NeedMore),
        Some(b'>') => Ok(p + 1),
        Some(_) => Err(ScanErr::Decline),
    }
}

fn expect_bytes(bytes: &[u8], pos: usize, want: &[u8]) -> Result<usize, ScanErr> {
    for (i, &w) in want.iter().enumerate() {
        let idx = pos.checked_add(i).ok_or(ScanErr::Decline)?;
        let b = *bytes.get(idx).ok_or(ScanErr::NeedMore)?;
        if b != w {
            return Err(ScanErr::Decline);
        }
    }
    pos.checked_add(want.len()).ok_or(ScanErr::Decline)
}

/// Scans an attribute `name = "value"` pair starting at `pos`.
pub fn read_attr_pair<'a>(
    bytes: &'a [u8],
    pos: usize,
    arena: &mut String,
) -> Result<(&'a [u8], TextRef, usize), ScanErr> {
    let (name, after_name) = scan_raw_name(bytes, pos)?;
    let eq_pos = skip_ordinary_ws(bytes, after_name);
    if bytes.get(eq_pos) != Some(&b'=') {
        return Err(if eq_pos >= bytes.len() {
            ScanErr::NeedMore
        } else {
            ScanErr::Decline
        });
    }
    let val_pos = skip_ordinary_ws(bytes, eq_pos + 1);
    let (val_ref, next_pos) = scan_attr_value(bytes, val_pos, arena)?;
    Ok((name, val_ref, next_pos))
}

fn scan_attr_value(
    bytes: &[u8],
    pos: usize,
    arena: &mut String,
) -> Result<(TextRef, usize), ScanErr> {
    let quote = match bytes.get(pos) {
        None => return Err(ScanErr::NeedMore),
        Some(&q @ (b'"' | b'\'')) => q,
        Some(_) => return Err(ScanErr::Decline),
    };
    let val_start = pos + 1;
    let mut p = val_start;
    let mut arena_start: Option<usize> = None;
    let mut chunk_start = val_start;

    loop {
        let b = *bytes.get(p).ok_or(ScanErr::NeedMore)?;
        if b == quote {
            return Ok((
                finish_text(bytes, val_start, chunk_start, p, arena_start, arena)?,
                p + 1,
            ));
        }
        if b == b'<' || b < 0x20 {
            return Err(ScanErr::Decline);
        }
        if b == b'&' {
            arena_start = Some(push_entity_step(bytes, chunk_start, p, arena_start, arena)?);
            let (ch, next_p) = decode_entity(bytes, p)?;
            arena.push(ch);
            p = next_p;
            chunk_start = next_p;
        } else {
            p += 1;
        }
    }
}

/// Scans element character data up to `<`, rejecting `]]>` and disallowed controls.
pub fn scan_text(
    bytes: &[u8],
    start: usize,
    arena: &mut String,
) -> Result<(TextRef, usize), ScanErr> {
    let mut p = start;
    let mut arena_start: Option<usize> = None;
    let mut chunk_start = start;

    loop {
        let b = *bytes.get(p).ok_or(ScanErr::NeedMore)?;
        if b == b'<' {
            return Ok((
                finish_text(bytes, start, chunk_start, p, arena_start, arena)?,
                p,
            ));
        }
        if b < 0x20 && b != b'\t' && b != b'\n' {
            return Err(ScanErr::Decline);
        }
        if b == b']' && bytes.get(p + 1) == Some(&b']') && bytes.get(p + 2) == Some(&b'>') {
            return Err(ScanErr::Decline);
        }
        if b == b'&' {
            arena_start = Some(push_entity_step(bytes, chunk_start, p, arena_start, arena)?);
            let (ch, next_p) = decode_entity(bytes, p)?;
            arena.push(ch);
            p = next_p;
            chunk_start = next_p;
        } else {
            p += 1;
        }
    }
}

fn push_entity_step(
    bytes: &[u8],
    chunk_start: usize,
    p: usize,
    arena_start: Option<usize>,
    arena: &mut String,
) -> Result<usize, ScanErr> {
    let start = arena_start.unwrap_or(arena.len());
    if p > chunk_start {
        let seg = bytes.get(chunk_start..p).ok_or(ScanErr::Decline)?;
        let s = std::str::from_utf8(seg).map_err(|_| ScanErr::Decline)?;
        arena.push_str(s);
    }
    Ok(start)
}

fn finish_text(
    bytes: &[u8],
    val_start: usize,
    chunk_start: usize,
    end: usize,
    arena_start: Option<usize>,
    arena: &mut String,
) -> Result<TextRef, ScanErr> {
    if let Some(a_start) = arena_start {
        if end > chunk_start {
            let seg = bytes.get(chunk_start..end).ok_or(ScanErr::Decline)?;
            arena.push_str(std::str::from_utf8(seg).map_err(|_| ScanErr::Decline)?);
        }
        return Ok(if a_start == arena.len() {
            TextRef::Empty
        } else {
            TextRef::Arena(a_start, arena.len())
        });
    }
    Ok(if val_start == end {
        TextRef::Empty
    } else {
        TextRef::Slice(val_start, end)
    })
}
