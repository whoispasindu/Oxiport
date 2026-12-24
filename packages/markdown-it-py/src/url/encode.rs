//! `mdurl.encode` and `mdurl.decode`.

use crate::chars::{byte, cut};

const HEX: &[u8; 16] = b"0123456789ABCDEF";

fn percent(value: u8, out: &mut String) {
    out.push('%');
    for half in [value >> 4, value & 15] {
        out.push(char::from(
            HEX.get(usize::from(half)).copied().unwrap_or(b'0'),
        ));
    }
}

pub fn encode(text: &str, keep: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        let (first, second) = (byte(text, at + 1), byte(text, at + 2));
        if c == '%' && first.is_ascii_hexdigit() && second.is_ascii_hexdigit() {
            out.push_str(cut(text, at, at + 3));
            chars.nth(1);
        } else if c.is_ascii_alphanumeric() || (c.is_ascii() && keep.contains(c)) {
            out.push(c);
        } else {
            let mut bytes = [0; 4];
            for value in c.encode_utf8(&mut bytes).bytes() {
                percent(value, &mut out);
            }
        }
    }
    out
}

/// The byte that `%xx` at a position stands for.
fn escaped(text: &str, pos: usize) -> Option<u8> {
    let digits = text.get(pos + 1..pos + 3)?;
    let valid = byte(text, pos) == b'%' && digits.bytes().all(|b| b.is_ascii_hexdigit());
    u8::from_str_radix(digits, 16).ok().filter(|_| valid)
}

/// Decodes the character that starts the run, and says how many escapes it took.
fn decode_one(run: &[u8], keep: &str, out: &mut String) -> usize {
    let first = run.first().copied().unwrap_or(0);
    if first < 0x80 {
        if keep.contains(char::from(first)) {
            percent(first, out);
        } else {
            out.push(char::from(first));
        }
        return 1;
    }
    let length = match first {
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => 0,
    };
    let follow = |bytes: &&[u8]| bytes.iter().skip(1).all(|b| b & 0xc0 == 0x80);
    let Some(bytes) = run.get(..length).filter(|_| length > 0).filter(follow) else {
        out.push('\u{fffd}');
        return 1;
    };
    match std::str::from_utf8(bytes) {
        Ok(found) => out.push_str(found),
        Err(_) => out.extend(std::iter::repeat_n('\u{fffd}', length)),
    }
    length
}

pub fn decode(text: &str, keep: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    let mut pos = 0;
    while let Some(found) = text.get(pos..).and_then(|rest| rest.find('%')) {
        let start = pos + found;
        let mut run = Vec::new();
        while let Some(value) = escaped(text, start + run.len() * 3) {
            run.push(value);
        }
        pos = start + 1.max(run.len() * 3);
        if run.is_empty() {
            continue;
        }
        out.push_str(cut(text, done, start));
        let mut at = 0;
        while let Some(rest) = run.get(at..).filter(|r| !r.is_empty()) {
            at += decode_one(rest, keep, &mut out);
        }
        done = pos;
    }
    out.push_str(cut(text, done, text.len()));
    out
}
