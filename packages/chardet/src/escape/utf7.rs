//! UTF-7: ASCII text with other characters as Base64 between a plus and a minus sign.

use std::ops::Range;

use crate::bytes::find;
use crate::tables::{is_lone_character, script_sets};

const EMBEDDED_RUN: usize = 4;

/// The longest name before the `@` of an email address, and the longest part of a domain.
const LONGEST_NAME: usize = 64;
const LONGEST_LABEL: usize = 63;

/// Whether characters are encoded somewhere. They have to begin within a range, and to end before a position.
pub fn has_characters(data: &[u8], starts: &Range<usize>, end: usize) -> bool {
    let mut position = 0;
    while let Some(plus) = find(data, b"+", position).filter(|plus| starts.contains(plus)) {
        let start = plus + 1;
        let next = data.get(start).copied();
        if next == Some(b'-') {
            position = start + 1;
            continue;
        }
        let run = |from: usize, to: usize, is_wanted: fn(u8) -> bool| {
            let rest = data[from..to].iter();
            from + rest.take_while(|byte| is_wanted(**byte)).count()
        };
        if next == Some(b'+') {
            position = run(start, data.len(), |byte| byte == b'+');
            continue;
        }
        if is_embedded(&data[..plus]) || is_in_address(&data[..plus], &data[start..]) {
            position = start;
            continue;
        }
        let stop = if start < end {
            run(start, end, is_base64)
        } else {
            start
        };
        let is_cut = stop == end && data.get(stop).is_some_and(|byte| is_base64(*byte));
        if !is_cut && is_text(&data[start..stop]) {
            return true;
        }
        position = stop;
    }
    false
}

fn base64(byte: u8) -> Option<u32> {
    let value = match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    };
    Some(u32::from(value))
}

fn is_base64(byte: u8) -> bool {
    base64(byte).is_some()
}

/// Whether the bytes before a plus sign are Base64 already.
fn is_embedded(before: &[u8]) -> bool {
    let text = before
        .iter()
        .rev()
        .filter(|it| !matches!(it, b'\n' | b'\r'));
    let run = text.take_while(|&&byte| is_base64(byte) || byte == b'=');
    run.take(EMBEDDED_RUN).count() == EMBEDDED_RUN
}

/// Whether a plus sign is in the name of an email address, like in `user+detail@example.com`.
fn is_in_address(before: &[u8], after: &[u8]) -> bool {
    let is_name =
        |byte: &u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~.".contains(byte);
    let is_domain = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'-';
    if !before.last().is_some_and(is_name) {
        return false;
    }
    let bytes = after.iter().take(LONGEST_NAME);
    let name = bytes.take_while(|byte| is_name(byte)).count();
    let Some(domain) = after[name..].strip_prefix(b"@") else {
        return false;
    };
    let bytes = domain.iter().take(LONGEST_LABEL);
    let label = bytes.take_while(|byte| is_domain(byte)).count();
    label > 0 && matches!(&domain[label..], [b'.', next, ..] if is_domain(next))
}

/// Whether Base64 has whole UTF-16 characters of scripts that are written together.
fn is_text(encoded: &[u8]) -> bool {
    if encoded.len() < 3 || !encoded.iter().any(u8::is_ascii_uppercase) {
        return false;
    }
    let (mut buffer, mut bits) = (0u32, 0);
    let mut is_high = false;
    let mut last = 0;
    let mut count = 0;
    let mut shared = u128::MAX;
    for value in encoded.iter().filter_map(|byte| base64(*byte)) {
        buffer = buffer << 6 | value;
        bits += 6;
        if bits < 16 {
            continue;
        }
        bits -= 16;
        last = (buffer >> bits) as u16;
        count += 1;
        shared &= script_sets(last);
        let is_low = matches!(last, 0xDC00..=0xDFFF);
        if is_low != is_high || shared == 0 {
            return false;
        }
        is_high = matches!(last, 0xD800..=0xDBFF);
    }
    let is_filled = buffer & ((1 << bits) - 1) & 0x3F == 0;
    !is_high && is_filled && (count != 1 || is_lone_character(last))
}
