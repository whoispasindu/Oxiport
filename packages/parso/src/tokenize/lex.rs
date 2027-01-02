//! One match of the tokenizer's ordered alternatives.

use super::Kind::{self, *};
use crate::stop::{Found, Watch};

pub(super) fn newline(text: &str) -> usize {
    if text.starts_with("\r\n") {
        2
    } else {
        usize::from(text.starts_with(['\r', '\n']))
    }
}

fn operator(text: &str, walrus: bool) -> Option<usize> {
    let first = *text.as_bytes().first()?;
    let end: usize = match first {
        b'(' | b')' | b'[' | b']' | b'{' | b'}' | b'~' | b';' | b',' => return Some(1),
        b'.' => return Some(if text.starts_with("...") { 3 } else { 1 }),
        b':' if !walrus => return Some(1),
        b'-' if text.starts_with("->") => return Some(2),
        b'*' | b'<' | b'>' | b'/' if text.as_bytes().get(1) == Some(&first) => 2,
        b if b"+-*/%&@\x60|^!=<>:".contains(&b) => 1,
        _ => return None,
    };
    Some(end.saturating_add(usize::from(text.as_bytes().get(end) == Some(&b'='))))
}

pub(super) fn quote(text: &str) -> Option<(&'static str, usize, bool)> {
    let mut prefix = text.bytes().take(2).map(|b| b.to_ascii_lowercase());
    let (len, f) = match (prefix.next()?, prefix.next()) {
        (b'r', Some(b'b')) | (b'b', Some(b'r')) => (2, false),
        (b'r', Some(b'f')) | (b'f', Some(b'r')) => (2, true),
        (b'f', _) => (1, true),
        (b'r' | b'u' | b'b', _) => (1, false),
        _ => (0, false),
    };
    let tail = text.get(len..)?;
    let q = match tail.as_bytes().first()? {
        b'\'' if tail.starts_with("'''") => "'''",
        b'"' if tail.starts_with("\"\"\"") => "\"\"\"",
        b'\'' => "'",
        b'"' => "\"",
        _ => return None,
    };
    Some((q, len.saturating_add(q.len()), f))
}

/// Finds the unescaped closing quote, or a continuation on the opening line.
pub(super) fn end(text: &str, q: &str, opening: bool, watch: &mut Watch) -> Found<Option<usize>> {
    let mut bytes = text.bytes().enumerate();
    while let Some((i, b)) = bytes.next() {
        watch.step()?;
        match b {
            b'\\' => match bytes.next() {
                Some((j, b'\n' | b'\r')) if opening => {
                    return Ok(Some(
                        j.saturating_add(newline(text.get(j..).unwrap_or_default())),
                    ));
                }
                None | Some((_, b'\n')) => break,
                _ => (),
            },
            b'\n' | b'\r' if opening => break,
            b'\'' | b'"' if text.get(i..).is_some_and(|r| r.starts_with(q)) => {
                return Ok(Some(i.saturating_add(q.len())));
            }
            _ => (),
        }
    }
    Ok(None)
}

fn string(text: &str, watch: &mut Watch) -> Found<Option<(Kind, usize)>> {
    if let Some((q, size, f)) = quote(text) {
        if f {
            return Ok(Some((FStart, size)));
        }
        if q.len() == 3 {
            return Ok(Some((Str, size)));
        }
        if let Some(n) = end(text.get(size..).unwrap_or_default(), q, true, watch)? {
            return Ok(Some((Str, size.saturating_add(n))));
        }
    }
    Ok(None)
}

pub(super) fn scan(text: &str, walrus: bool, watch: &mut Watch) -> Found<(Kind, usize)> {
    let first = text.as_bytes().first().copied().unwrap_or_default();
    if first == b'\\' {
        let n = newline(text.get(1..).unwrap_or_default());
        if n > 0 {
            return Ok((Op, 1usize.saturating_add(n)));
        }
    }
    if first == b'#' {
        return Ok((Comment, text.find(['\r', '\n']).unwrap_or(text.len())));
    }
    if matches!(
        first,
        b'"' | b'\'' | b'f' | b'F' | b'b' | b'B' | b'r' | b'R' | b'u' | b'U'
    ) && let Some(found) = string(text, watch)?
    {
        return Ok(found);
    }
    if first.is_ascii_digit() || first == b'.' {
        let n = super::number::scan(text, watch)?;
        if n > 0 {
            return Ok((Number, n));
        }
    }
    if first == b'\r' || first == b'\n' {
        return Ok((Newline, newline(text)));
    }
    if let Some(n) = operator(text, walrus) {
        return Ok((Op, n));
    }
    let mut n = 0usize;
    for b in text.bytes() {
        if !(b.is_ascii_alphanumeric() || b == b'_' || !b.is_ascii()) {
            break;
        }
        watch.step()?;
        n = n.saturating_add(1);
    }
    Ok(if n == 0 { (Error, 1) } else { (Name, n) })
}
