//! JSON Pointer parsing, indexing, and formatting.

use std::borrow::Cow;
use std::fmt::Write;

/// One segment of a JSON Pointer path.
#[derive(Debug, Clone, Copy)]
pub enum Segment<'a> {
    Key(&'a str),
    Index(usize),
}

fn unescape(part: &str) -> Option<Cow<'_, str>> {
    if !part.contains('~') {
        return Some(Cow::Borrowed(part));
    }
    let mut out = String::with_capacity(part.len());
    let mut chars = part.chars();
    while let Some(ch) = chars.next() {
        if ch == '~' {
            match chars.next()? {
                '0' => out.push('~'),
                '1' => out.push('/'),
                _ => return None,
            }
        } else {
            out.push(ch);
        }
    }
    Some(Cow::Owned(out))
}

/// Parses a JSON Pointer string into its unescaped parts, or returns `None` if invalid.
pub fn parse(path: &str) -> Option<Vec<Cow<'_, str>>> {
    if path.is_empty() {
        return Some(Vec::new());
    }
    let rest = path.strip_prefix('/')?;
    let mut parts = Vec::new();
    for raw in rest.split('/') {
        parts.push(unescape(raw)?);
    }
    Some(parts)
}

/// Parses a JSON Pointer array index matching `0|[1-9][0-9]*` as a `usize`.
pub fn index(part: &str) -> Option<usize> {
    if part == "0" {
        return Some(0);
    }
    let (&first, rest) = part.as_bytes().split_first()?;
    if !matches!(first, b'1'..=b'9') || !rest.iter().all(u8::is_ascii_digit) {
        return None;
    }
    part.parse().ok()
}

fn push_escaped(out: &mut String, part: &str) {
    out.push('/');
    if !part.contains(['~', '/']) {
        out.push_str(part);
        return;
    }
    for ch in part.chars() {
        match ch {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            _ => out.push(ch),
        }
    }
}

/// Formats path segments into a JSON Pointer string.
pub fn join(parts: &[Segment<'_>]) -> String {
    let mut out = String::new();
    for &segment in parts {
        match segment {
            Segment::Key(key) => push_escaped(&mut out, key),
            Segment::Index(idx) => {
                out.push('/');
                let _ = write!(out, "{idx}");
            }
        }
    }
    out
}
