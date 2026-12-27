//! Parsing helpers for XML declarations, root namespace bindings, and container start tags.

use std::collections::HashMap;

use super::entity::unescape_ns_value;
use super::xml::{MAIN_NS, is_name_char, is_name_start, is_xml_ws};

/// Outcome of validating the root start tag and its namespace declarations.
pub enum RootParse {
    Ok(String, HashMap<String, String>),
    Passthrough,
    NotForRust,
}

/// Checks whether leading bytes indicate UTF-16/32 or another unsupported BOM.
pub fn has_unsupported_bom(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF])
        || bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00])
        || bytes.starts_with(&[0xFE, 0xFF])
        || bytes.starts_with(&[0xFF, 0xFE])
        || bytes.starts_with(&[0x00, 0x3C])
        || bytes.starts_with(&[0x3C, 0x00])
}

/// Checks whether `rest` begins with a case-insensitive `<?xml` target.
pub fn is_xml_decl_start(rest: &[u8]) -> bool {
    let Some(head) = rest.get(..5) else {
        return false;
    };
    if !head.starts_with(b"<?")
        || !head
            .get(2..5)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"xml"))
    {
        return false;
    }
    rest.get(5)
        .is_none_or(|&b| is_xml_ws(b) || b == b'?' || !is_name_char(b))
}

/// Validates an XML 1.0 declaration body (`version="1.0"`, optional UTF-8 `encoding`, optional `standalone`).
pub fn validate_xml_decl(body: &[u8]) -> bool {
    if std::str::from_utf8(body).is_err() {
        return false;
    }
    let Some((val, mut pos)) = read_pseudo_attr(body, skip_ws(body, 0), b"version") else {
        return false;
    };
    if val != b"1.0" {
        return false;
    }
    let Some(next_pos) = advance_decl_sep(body, pos) else {
        return skip_ws(body, pos) == body.len();
    };
    pos = next_pos;
    if let Some((enc, next)) = read_pseudo_attr(body, pos, b"encoding") {
        if !enc.eq_ignore_ascii_case(b"utf-8") {
            return false;
        }
        pos = next;
        let Some(after_enc) = advance_decl_sep(body, pos) else {
            return skip_ws(body, pos) == body.len();
        };
        pos = after_enc;
    }
    read_pseudo_attr(body, pos, b"standalone").is_some_and(|(sd, next)| {
        (sd == b"yes" || sd == b"no") && skip_ws(body, next) == body.len()
    })
}

fn advance_decl_sep(body: &[u8], pos: usize) -> Option<usize> {
    let ws = skip_ws(body, pos);
    (ws < body.len() && ws > pos).then_some(ws)
}

fn read_pseudo_attr<'a>(body: &'a [u8], pos: usize, name: &[u8]) -> Option<(&'a [u8], usize)> {
    if !body.get(pos..)?.starts_with(name) {
        return None;
    }
    let mut p = skip_ws(body, pos + name.len());
    if body.get(p) != Some(&b'=') {
        return None;
    }
    p = skip_ws(body, p + 1);
    let quote = match body.get(p) {
        Some(&q @ (b'"' | b'\'')) => q,
        _ => return None,
    };
    let val_start = p + 1;
    let rel_end = body.get(val_start..)?.iter().position(|&b| b == quote)?;
    Some((
        body.get(val_start..val_start + rel_end)?,
        val_start + rel_end + 1,
    ))
}

/// Finds the end of a start tag (`>` or `/>`) starting at `<`.
/// Returns `None` on syntax error, `Some(None)` when incomplete, `Some(Some((end, self_closing)))` when found.
pub fn find_start_tag_end(bytes: &[u8], start: usize) -> Option<Option<(usize, bool)>> {
    let mut p = start + 1;
    let mut quote: u8 = 0;
    while let Some(&b) = bytes.get(p) {
        if quote != 0 {
            if b == b'<' {
                return None;
            }
            if b == quote {
                quote = 0;
            }
        } else if b == b'"' || b == b'\'' {
            quote = b;
        } else if b == b'<' {
            return None;
        } else if b == b'>' {
            return Some(Some((p + 1, false)));
        } else if b == b'/' {
            return match bytes.get(p + 1) {
                None => Some(None),
                Some(b'>') => Some(Some((p + 2, true))),
                Some(_) => None,
            };
        }
        p += 1;
    }
    Some(None)
}

/// Parses the root start tag, validates its main namespace, and collects prefix bindings.
pub fn parse_root_start(slice: &[u8], root_local: &[u8]) -> RootParse {
    let Some((name, pos)) = scan_tag_name_loose(slice, 1) else {
        return RootParse::NotForRust;
    };
    let (root_pfx, local) = split_qname(name);
    if local != root_local || (!root_pfx.is_empty() && !is_ascii_name(root_pfx)) {
        return RootParse::Passthrough;
    }
    let (default_ns, namespaces) = match collect_root_ns(slice, pos) {
        Ok(res) => res,
        Err(early) => return early,
    };
    if root_pfx.is_empty() {
        return if default_ns.as_deref() == Some(MAIN_NS) {
            RootParse::Ok(String::new(), namespaces)
        } else {
            RootParse::Passthrough
        };
    }
    let Ok(pfx_str) = std::str::from_utf8(root_pfx) else {
        return RootParse::Passthrough;
    };
    if namespaces.get(pfx_str).map(String::as_str) != Some(MAIN_NS) {
        return RootParse::Passthrough;
    }
    RootParse::Ok(pfx_str.to_owned(), namespaces)
}

fn collect_root_ns(
    slice: &[u8],
    mut pos: usize,
) -> Result<(Option<String>, HashMap<String, String>), RootParse> {
    let mut seen: Vec<&[u8]> = Vec::new();
    let mut default_ns: Option<String> = None;
    let mut namespaces: HashMap<String, String> = HashMap::new();

    loop {
        let ws = skip_ws(slice, pos);
        let had_ws = ws > pos;
        pos = ws;
        if slice.get(pos) == Some(&b'>') {
            return Ok((default_ns, namespaces));
        }
        if !had_ws {
            return Err(RootParse::NotForRust);
        }
        let (aname, aval, next) = read_loose_attr(slice, pos).ok_or(RootParse::NotForRust)?;
        if seen.contains(&aname) {
            return Err(RootParse::NotForRust);
        }
        seen.push(aname);
        pos = next;
        record_ns_attr(aname, aval, &mut default_ns, &mut namespaces)?;
    }
}

fn record_ns_attr(
    aname: &[u8],
    aval: &[u8],
    default_ns: &mut Option<String>,
    namespaces: &mut HashMap<String, String>,
) -> Result<(), RootParse> {
    if aname == b"xmlns" {
        *default_ns = Some(unescape_ns_value(aval).ok_or(RootParse::Passthrough)?);
    } else if let Some(pfx) = aname.strip_prefix(b"xmlns:") {
        if pfx.is_empty() || pfx == b"xmlns" {
            return Err(RootParse::NotForRust);
        }
        let uri = unescape_ns_value(aval).ok_or(RootParse::Passthrough)?;
        if uri.is_empty() {
            return Err(RootParse::NotForRust);
        }
        if pfx != b"xml"
            && is_ascii_name(pfx)
            && let Ok(pfx_str) = std::str::from_utf8(pfx)
        {
            namespaces.insert(pfx_str.to_owned(), uri);
        }
    }
    Ok(())
}

/// Checks whether a start tag contains any `xmlns` or `xmlns:*` attribute.
pub fn start_tag_has_xmlns(slice: &[u8]) -> Option<bool> {
    let (_, mut pos) = scan_tag_name_loose(slice, 1)?;
    loop {
        let ws = skip_ws(slice, pos);
        let had_ws = ws > pos;
        pos = ws;
        if slice.get(pos) == Some(&b'>') {
            return Some(false);
        }
        if !had_ws {
            return None;
        }
        let (aname, _, next) = read_loose_attr(slice, pos)?;
        if aname == b"xmlns" || aname.starts_with(b"xmlns:") {
            return Some(true);
        }
        pos = next;
    }
}

fn read_loose_attr(slice: &[u8], pos: usize) -> Option<(&[u8], &[u8], usize)> {
    let mut p = pos;
    while let Some(&b) = slice.get(p) {
        if is_xml_ws(b) || b == b'=' {
            break;
        }
        if matches!(b, b'<' | b'>' | b'/' | b'"' | b'\'') {
            return None;
        }
        p += 1;
    }
    let name = (p > pos).then(|| slice.get(pos..p))??;
    p = skip_ws(slice, p);
    if slice.get(p) != Some(&b'=') {
        return None;
    }
    p = skip_ws(slice, p + 1);
    let quote = match slice.get(p) {
        Some(&q @ (b'"' | b'\'')) => q,
        _ => return None,
    };
    let val_start = p + 1;
    let rel_end = slice.get(val_start..)?.iter().position(|&b| b == quote)?;
    Some((
        name,
        slice.get(val_start..val_start + rel_end)?,
        val_start + rel_end + 1,
    ))
}

/// Scans a raw tag name up to XML whitespace, `/`, or `>`.
pub fn scan_tag_name_loose(bytes: &[u8], start: usize) -> Option<(&[u8], usize)> {
    let mut p = start;
    while let Some(&b) = bytes.get(p) {
        if is_xml_ws(b) || b == b'/' || b == b'>' {
            return (p > start).then(|| bytes.get(start..p).map(|s| (s, p)))?;
        }
        p += 1;
    }
    None
}

/// Splits a qualified XML name into `(prefix, local)`.
pub fn split_qname(name: &[u8]) -> (&[u8], &[u8]) {
    match name.iter().position(|&b| b == b':') {
        Some(idx) => (
            name.get(..idx).unwrap_or(&[]),
            name.get(idx + 1..).unwrap_or(&[]),
        ),
        None => (&[], name),
    }
}

/// Checks whether `name` equals `{prefix}:{local}` (or `local` when `prefix` is empty).
pub fn matches_prefixed(name: &[u8], prefix: &str, local: &[u8]) -> bool {
    let (p, l) = split_qname(name);
    p == prefix.as_bytes() && l == local
}

/// Checks whether the local part of `name` equals `local`.
pub fn has_local_name(name: &[u8], local: &[u8]) -> bool {
    split_qname(name).1 == local
}

/// Skips XML 1.0 whitespace starting at `pos`.
pub fn skip_ws(bytes: &[u8], mut pos: usize) -> usize {
    while matches!(bytes.get(pos), Some(&b) if is_xml_ws(b)) {
        pos += 1;
    }
    pos
}

/// Searches for `needle` in `haystack`.
pub fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn is_ascii_name(bytes: &[u8]) -> bool {
    bytes.first().is_some_and(|&b| is_name_start(b))
        && bytes
            .get(1..)
            .is_some_and(|r| r.iter().all(|&b| is_name_char(b)))
}
