//! Numbers, strings and characters. All functions get the rest of the text.

use crate::kind::Kind;
use crate::stop::{Found, Stop};

fn is(rest: &[u8], at: usize, test: impl Fn(&u8) -> bool) -> bool {
    rest.get(at).is_some_and(test)
}

/// The end of digits that can have single quotes between them.
pub fn digits(rest: &[u8], mut at: usize, test: impl Fn(&u8) -> bool + Copy) -> usize {
    if !is(rest, at, test) {
        return at;
    }
    loop {
        at += 1;
        if is(rest, at, |byte| *byte == b'\'') && is(rest, at + 1, test) {
            at += 1;
        } else if !is(rest, at, test) {
            return at;
        }
    }
}

/// The end of an exponent, if there is one.
fn exponent(rest: &[u8], at: usize, letter: u8) -> Option<usize> {
    if !is(rest, at, |byte| byte.eq_ignore_ascii_case(&letter)) {
        return None;
    }
    let start = at + 1 + usize::from(is(rest, at + 1, |byte| matches!(byte, b'+' | b'-')));
    let end = digits(rest, start, u8::is_ascii_digit);
    (end > start).then_some(end)
}

/// How long the first of `endings` is that the rest starts with.
fn ending(rest: &[u8], at: usize, endings: &[&str]) -> usize {
    let rest = rest.get(at..).unwrap_or_default();
    let found = endings.iter().find(|end| rest.starts_with(end.as_bytes()));
    at + found.map_or(0, |end| end.len())
}

fn whole_ending(rest: &[u8], at: usize) -> usize {
    const ENDINGS: [&str; 32] = [
        "uwb", "uWB", "Uwb", "UWB", "wbu", "wbU", "WBu", "WBU", "wb", "WB", "ull", "Ull", "uLL",
        "ULL", "llu", "llU", "ll", "LLu", "LLU", "LL", "ul", "uL", "Ul", "UL", "lu", "lU", "Lu",
        "LU", "l", "L", "u", "U",
    ];
    ending(rest, at, &ENDINGS)
}

fn float_ending(rest: &[u8], at: usize) -> usize {
    ending(
        rest,
        at,
        &["df", "dd", "dl", "DF", "DD", "DL", "F", "f", "L", "l"],
    )
}

/// The end of a number with a point or an exponent. `start` is where its digits start.
fn float(
    rest: &[u8],
    start: usize,
    test: impl Fn(&u8) -> bool + Copy,
    letter: u8,
) -> Option<usize> {
    let whole = digits(rest, start, test);
    let mut end = whole;
    if is(rest, whole, |byte| *byte == b'.') {
        end = digits(rest, whole + 1, test);
        if whole == start && end == whole + 1 {
            return None;
        }
    }
    let is_plain_enough = end > whole && letter == b'e';
    let found = if end > start {
        exponent(rest, end, letter)
    } else {
        None
    };
    found.or(is_plain_enough.then_some(end))
}

/// The kind and the length of a number.
pub fn number(rest: &[u8]) -> Found<(Kind, usize)> {
    let is_with = |letter| {
        rest.first() == Some(&b'0') && is(rest, 1, |byte: &u8| byte.eq_ignore_ascii_case(letter))
    };
    if is_with(&b'x') {
        if let Some(end) = float(rest, 2, u8::is_ascii_hexdigit, b'p') {
            return Ok((Kind::Float, ending(rest, end, &["F", "f", "L", "l"])));
        }
        let end = digits(rest, 2, u8::is_ascii_hexdigit);
        return Ok((Kind::Int, whole_ending(rest, if end > 2 { end } else { 1 })));
    }
    if let Some(end) = float(rest, 0, u8::is_ascii_digit, b'e') {
        return Ok((Kind::Float, float_ending(rest, end)));
    }
    if is_with(&b'b') {
        let end = digits(rest, 2, |byte| matches!(byte, b'0' | b'1'));
        return Ok((Kind::Int, whole_ending(rest, if end > 2 { end } else { 1 })));
    }
    if rest.first() != Some(&b'0') {
        return Ok((
            Kind::Int,
            whole_ending(rest, digits(rest, 0, u8::is_ascii_digit)),
        ));
    }
    let end = digits(rest, 0, |byte| matches!(byte, b'0'..=b'7'));
    let next = end + usize::from(is(rest, end, |byte| *byte == b'\''));
    if is(rest, next, |byte| matches!(byte, b'8' | b'9')) {
        return Err(Stop::NotMine);
    }
    Ok((Kind::Int, whole_ending(rest, end)))
}

/// Whether a letter or sign can follow a backslash.
fn is_escape(byte: &u8) -> bool {
    byte.is_ascii_alphabetic()
        || matches!(
            byte,
            b'.' | b'_' | b'~' | b'!' | b'=' | b'&' | b'^' | b'-' | b'\\' | b'?' | b'\'' | b'"'
        )
}

/// The length of a string with its quotes.
pub fn string(rest: &[u8]) -> Found<usize> {
    let mut at = 1;
    loop {
        match rest.get(at) {
            Some(b'"') => return Ok(at + 1),
            Some(b'\\')
                if is(rest, at + 1, |byte| {
                    is_escape(byte) || byte.is_ascii_digit()
                }) =>
            {
                at += 2;
            }
            None | Some(b'\\' | b'\n') => return Err(Stop::NotMine),
            Some(_) => at += 1,
        }
    }
}

/// How many characters there are between single quotes, at most four, and the length of all of it.
pub fn characters(rest: &[u8]) -> Option<(usize, usize)> {
    let mut at = 1;
    let mut count = 0;
    loop {
        match rest.get(at)? {
            b'\'' => return (count > 0).then_some((count, at + 1)),
            b'\n' => return None,
            b'\\' => at = escape(rest, at + 1)?,
            byte if byte.is_ascii() => at += 1,
            _ => {
                let more = rest.get(at + 1..).unwrap_or_default();
                at += 1 + more.iter().take_while(|byte| **byte & 0xc0 == 0x80).count();
            }
        }
        count += 1;
        if count > 4 {
            return None;
        }
    }
}

/// The end of what follows a backslash.
fn escape(rest: &[u8], at: usize) -> Option<usize> {
    let run = |start: usize, test: fn(&u8) -> bool| {
        let rest = rest.get(start..).unwrap_or_default();
        rest.iter().take_while(|byte| test(byte)).count()
    };
    let hex = run(at + 1, u8::is_ascii_hexdigit);
    match rest.get(at)? {
        b'x' => Some(at + 1 + hex),
        b'u' if hex >= 4 => Some(at + 5),
        b'U' if hex >= 8 => Some(at + 9),
        b'0'..=b'9' => {
            let end = at + run(at, u8::is_ascii_digit);
            is(rest, end, u8::is_ascii).then_some(end)
        }
        byte => is_escape(byte).then_some(at + 1),
    }
}
