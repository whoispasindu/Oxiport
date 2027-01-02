//! Linear boundary searches, padding scans, and HTTP token validation.

use memchr::memmem::Finder;

use crate::stop::{Found, Watch};

const TOKEN_CHARS: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!#$%&'*+-.^_`|~";

const fn build_token_table() -> [bool; 256] {
    let mut table = [false; 256];
    let mut i = 0;
    while i < TOKEN_CHARS.len() {
        table[TOKEN_CHARS[i] as usize] = true;
        i += 1;
    }
    table
}

const TOKEN_TABLE: [bool; 256] = build_token_table();

/// Returns whether every byte in `bytes` is a valid HTTP header token character.
pub fn is_token_slice(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .all(|&b| TOKEN_TABLE.get(usize::from(b)).copied().unwrap_or(false))
}

/// Skips spaces and horizontal tabs starting at `pos`.
pub fn skip_padding(data: &[u8], mut pos: usize) -> usize {
    while let Some(&b) = data.get(pos) {
        if b == b' ' || b == b'\t' {
            pos += 1;
        } else {
            break;
        }
    }
    pos
}

/// Skips CR and LF bytes starting at `pos`.
pub fn skip_crlf(data: &[u8], mut pos: usize) -> usize {
    while let Some(&b) = data.get(pos) {
        if b == b'\r' || b == b'\n' {
            pos += 1;
        } else {
            break;
        }
    }
    pos
}

/// Checks the `_boundary_re` lookahead immediately after a candidate boundary.
pub fn is_boundary_follow(data: &[u8], after: usize) -> bool {
    let Some(rest) = data.get(after..) else {
        return false;
    };
    matches!(
        rest,
        [] | [b'\r' | b'-'] | [b' ' | b'\t', ..] | [b'\r', b'\n', ..] | [b'-', b'-', ..]
    )
}

/// Finds the next candidate boundary matching `_boundary_re`.
pub fn find_boundary(
    finder: &Finder<'_>,
    data: &[u8],
    mut pos: usize,
    blen: usize,
    watch: &mut Watch,
) -> Found<Option<usize>> {
    while let Some(rest) = data.get(pos..) {
        watch.step()?;
        let Some(rel) = finder.find(rest) else {
            return Ok(None);
        };
        let found = pos + rel;
        let after = found + blen;
        if is_boundary_follow(data, after) {
            return Ok(Some(found));
        }
        pos = after;
    }
    Ok(None)
}

/// Checks the `_preamble_re` lookahead and returns `(matched, next_search_pos)`.
pub fn is_preamble_follow(data: &[u8], after: usize) -> (bool, usize) {
    let Some(rest) = data.get(after..) else {
        return (false, data.len());
    };
    match rest {
        [] | [b'\r' | b'-'] | [b'\r', b'\n', ..] | [b'-', b'-', ..] => (true, after),
        [b' ' | b'\t', ..] => {
            let pad_end = skip_padding(data, after);
            let ok = matches!(data.get(pad_end..), Some([] | [b'\r'] | [b'\r', b'\n', ..]));
            (ok, pad_end)
        }
        _ => (false, after),
    }
}

/// Finds the next candidate boundary matching `_preamble_re`.
pub fn find_preamble_boundary(
    finder: &Finder<'_>,
    data: &[u8],
    mut pos: usize,
    blen: usize,
    watch: &mut Watch,
) -> Found<Option<usize>> {
    while let Some(rest) = data.get(pos..) {
        watch.step()?;
        let Some(rel) = finder.find(rest) else {
            return Ok(None);
        };
        let found = pos + rel;
        let after = found + blen;
        let (matched, next) = is_preamble_follow(data, after);
        if matched {
            return Ok(Some(found));
        }
        pos = next;
    }
    Ok(None)
}

/// Returns the length of any partial boundary prefix at the end of `data`.
pub fn partial_tail(data: &[u8], boundary: &[u8], start: usize) -> usize {
    let Some(blen_minus_1) = boundary.len().checked_sub(1) else {
        return 0;
    };
    let tail_start = start.max(data.len().saturating_sub(blen_minus_1));
    let Some(tail) = data.get(tail_start..) else {
        return 0;
    };
    let Some(rel) = memchr::memrchr(b'\r', tail) else {
        return 0;
    };
    let k = tail_start + rel;
    match data.get(k..) {
        Some(slice) if boundary.starts_with(slice) => data.len() - k,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use memchr::memmem::Finder;

    use super::*;

    #[test]
    fn boundary_and_preamble_lookahead() {
        let boundary = b"\r\n--b";
        let finder = Finder::new(boundary);
        let mut watch = Watch::default();

        let data = b"xx\r\n--bX\r\n--b \tX\r\n--b \t\r\nrest";
        let b_pos = find_boundary(&finder, data, 0, boundary.len(), &mut watch).ok();
        let p_pos = find_preamble_boundary(&finder, data, 0, boundary.len(), &mut watch).ok();
        assert_eq!(b_pos, Some(Some(8)));
        assert_eq!(p_pos, Some(Some(16)));

        let end_cr = b"xx\r\n--b \t\r";
        let p_cr = find_preamble_boundary(&finder, end_cr, 0, boundary.len(), &mut watch).ok();
        assert_eq!(p_cr, Some(Some(2)));

        let end_hyph = b"xx\r\n--b-";
        let p_hyph = find_preamble_boundary(&finder, end_hyph, 0, boundary.len(), &mut watch).ok();
        assert_eq!(p_hyph, Some(Some(2)));
    }

    #[test]
    fn partial_tail_and_tokens() {
        assert_eq!(partial_tail(b"abc\r\n--", b"\r\n--bound", 0), 4);
        assert_eq!(partial_tail(b"abc\r\n-x", b"\r\n--bound", 0), 0);
        assert_eq!(partial_tail(b"abc\r", b"\r\n--bound", 0), 1);
        assert!(is_token_slice(b"Content-Disposition"));
        assert!(!is_token_slice(b"Bad Header"));
        assert!(!is_token_slice(b"Bad\x80Header"));
    }
}
