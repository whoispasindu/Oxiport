//! Pure Rust token scanners for PDF content streams.

use crate::filters::is_pdf_whitespace;
use crate::scan::{self, Scan};
use crate::stop::{Found, Watch};

/// Maximum number token length that never hits `NumberObject._LENGTH_LIMIT` chunk checks.
const MAX_NUMBER_LEN: usize = 47;
/// Maximum operator length that never hits `ContentStream._OPERATOR_LENGTH_LIMIT` chunk checks.
const MAX_OPERATOR_LEN: usize = 111;
/// Maximum name body length (after `/`) that never hits `NameObject._LENGTH_LIMIT` chunk checks.
const MAX_NAME_BODY_LEN: usize = 4079;

/// Parsed numeric token ready to construct a `FloatObject` or `NumberObject`.
#[derive(Debug, PartialEq)]
pub enum NumberKind<'a> {
    Float(f64),
    IntSmall(i64),
    IntBig(&'a [u8]),
}

/// Element inside a flat PDF array such as a `TJ` operand.
#[derive(Debug, PartialEq)]
pub enum ArrayItem<'a> {
    Number(NumberKind<'a>),
    Name(&'a str),
    RawString(Vec<u8>),
}

/// Skips leading PDF whitespace (`WHITESPACES`) starting at `pos`.
pub fn skip_pdf_ws(data: &[u8], mut pos: usize) -> usize {
    while let Some(&byte) = data.get(pos) {
        if !is_pdf_whitespace(byte) {
            break;
        }
        pos += 1;
    }
    pos
}

fn is_array_ws(byte: u8) -> bool {
    is_pdf_whitespace(byte) || byte == 0x0b
}

fn is_re_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c' | b'\x0b')
}

fn is_delim_or_space(byte: u8) -> bool {
    is_re_space(byte)
        || matches!(
            byte,
            b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
        )
}

fn is_number_char(byte: u8) -> bool {
    matches!(byte, b'+' | b',' | b'-' | b'.' | b'0'..=b'9')
}

fn is_simple_name_char(byte: u8) -> bool {
    (0x21..=0x7e).contains(&byte)
        && !matches!(
            byte,
            b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%' | b'#'
        )
}

fn followed_by_indirect_ref(rest: &[u8]) -> bool {
    let mut idx = 0usize;
    let start_ws1 = idx;
    while rest.get(idx).is_some_and(|&b| is_re_space(b)) {
        idx += 1;
    }
    if idx == start_ws1 {
        return false;
    }
    let start_digits = idx;
    while rest.get(idx).is_some_and(u8::is_ascii_digit) {
        idx += 1;
    }
    if idx == start_digits {
        return false;
    }
    let start_ws2 = idx;
    while rest.get(idx).is_some_and(|&b| is_re_space(b)) {
        idx += 1;
    }
    if idx == start_ws2 || rest.get(idx) != Some(&b'R') {
        return false;
    }
    !rest.get(idx + 1).is_some_and(u8::is_ascii_alphabetic)
}

/// Scans a simple float or integer matching `_CONTENT_STREAM_SIMPLE_TOKEN`.
pub fn scan_number(data: &[u8], pos: usize) -> Option<(NumberKind<'_>, usize)> {
    let mut end = pos;
    while data.get(end).is_some_and(|&b| is_number_char(b)) {
        end += 1;
    }
    let len = end - pos;
    if len == 0 || len > MAX_NUMBER_LEN {
        return None;
    }
    let raw = data.get(pos..end)?;
    let body = if matches!(raw.first(), Some(b'+' | b'-')) {
        raw.get(1..)?
    } else {
        raw
    };
    let mut dots = 0usize;
    let mut digits = 0usize;
    for &byte in body {
        if byte.is_ascii_digit() {
            digits += 1;
        } else if byte == b'.' {
            dots += 1;
            if dots > 1 {
                return None;
            }
        } else {
            return None;
        }
    }
    if digits == 0 {
        return None;
    }
    let text = std::str::from_utf8(raw).ok()?;
    if dots == 1 {
        let value = text.parse::<f64>().ok()?;
        return value.is_finite().then_some((NumberKind::Float(value), end));
    }
    if followed_by_indirect_ref(data.get(end..)?) {
        return None;
    }
    match text.parse::<i64>() {
        Ok(value) => Some((NumberKind::IntSmall(value), end)),
        Err(_) => Some((NumberKind::IntBig(raw), end)),
    }
}

/// Scans a printable ASCII `/Name` without `#` escapes matching `_CONTENT_STREAM_SIMPLE_TOKEN`.
pub fn scan_simple_name(data: &[u8], pos: usize) -> Option<(&str, usize)> {
    if data.get(pos) != Some(&b'/') {
        return None;
    }
    let mut end = pos + 1;
    while data.get(end).is_some_and(|&b| is_simple_name_char(b)) {
        end += 1;
    }
    if end - (pos + 1) > MAX_NAME_BODY_LEN {
        return None;
    }
    if data.get(end).is_some_and(|&next| !is_delim_or_space(next)) {
        return None;
    }
    let text = std::str::from_utf8(data.get(pos..end)?).ok()?;
    Some((text, end))
}

/// Decode complete hex escapes for names that can be read as UTF-8.
pub fn escaped_name(data: &[u8], pos: usize) -> Option<(String, usize)> {
    let mut end = pos;
    let mut name = Vec::new();
    if data.get(pos) != Some(&b'/') {
        return None;
    }
    name.push(b'/');
    end += 1;
    while let Some(&b) = data.get(end) {
        if is_delim_or_space(b) {
            break;
        }
        if b == b'#' {
            let hex = data.get(end + 1..end + 3)?;
            if !hex.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            name.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            end += 3;
        } else {
            name.push(b);
            end += 1;
        }
        if end - pos > MAX_NAME_BODY_LEN + 1 {
            return None;
        }
    }
    Some((String::from_utf8(name).ok()?, end))
}

/// Scans a content stream operator other than `BI` matching `_CONTENT_STREAM_SIMPLE_TOKEN`.
pub fn scan_operator(data: &[u8], pos: usize) -> Option<(&[u8], usize)> {
    let &first = data.get(pos)?;
    if !(first.is_ascii_alphabetic() || first == b'\'' || first == b'"') {
        return None;
    }
    let mut end = pos + 1;
    while data.get(end).is_some_and(|&b| !is_delim_or_space(b)) {
        end += 1;
    }
    let op = data.get(pos..end)?;
    if op.len() > MAX_OPERATOR_LEN || op == b"BI" {
        return None;
    }
    Some((op, end))
}

pub fn scan_array_item(
    data: &[u8],
    cur: usize,
    allow_strings: bool,
) -> Option<(ArrayItem<'_>, usize)> {
    let &byte = data.get(cur)?;
    match byte {
        b'+' | b',' | b'-' | b'.' | b'0'..=b'9' => {
            let (num, next) = scan_number(data, cur)?;
            Some((ArrayItem::Number(num), next))
        }
        b'(' if allow_strings => {
            let Scan::Done(raw, used) = scan::string::scan(data.get(cur..)?, true) else {
                return None;
            };
            Some((ArrayItem::RawString(raw), cur + used))
        }
        b'<' if allow_strings && data.get(cur + 1) != Some(&b'<') => {
            let Scan::Done(raw, used) = scan::hex_string::scan(data.get(cur..)?, true) else {
                return None;
            };
            Some((ArrayItem::RawString(raw), cur + used))
        }
        b'/' => {
            let (name, next) = scan_simple_name(data, cur)?;
            Some((ArrayItem::Name(name), next))
        }
        _ => None,
    }
}

/// Scans a flat array of numbers, strings and simple names up to `max_items`.
pub fn scan_flat_array<'a>(
    data: &'a [u8],
    pos: usize,
    allow_strings: bool,
    max_items: usize,
    watch: &mut Watch,
) -> Found<Option<(Vec<ArrayItem<'a>>, usize)>> {
    if data.get(pos) != Some(&b'[') {
        return Ok(None);
    }
    let mut cur = pos + 1;
    let mut items = Vec::new();
    loop {
        watch.step()?;
        while data.get(cur).is_some_and(|&b| is_array_ws(b)) {
            cur += 1;
        }
        let Some(&byte) = data.get(cur) else {
            return Ok(None);
        };
        if byte == b']' {
            return Ok(Some((items, cur + 1)));
        }
        if items.len() >= max_items {
            return Ok(None);
        }
        let Some((item, next)) = scan_array_item(data, cur, allow_strings) else {
            return Ok(None);
        };
        items.push(item);
        cur = next;
    }
}
