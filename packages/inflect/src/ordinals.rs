//! Ordinal suffixes for digits and number words.

use crate::engine::{Answer, Declined, plain};

const ORDINALS: &[(&str, &str)] = &[
    ("ty", "tieth"),
    ("one", "first"),
    ("two", "second"),
    ("three", "third"),
    ("five", "fifth"),
    ("eight", "eighth"),
    ("nine", "ninth"),
    ("twelve", "twelfth"),
];

pub(crate) fn is_nth_suff(text: &str) -> bool {
    matches!(text, "st" | "nd" | "rd" | "th")
}

pub(crate) fn sub_ord(val: &str) -> String {
    for &(suffix, replacement) in ORDINALS {
        if let Some(stem) = val.strip_suffix(suffix) {
            return format!("{stem}{replacement}");
        }
    }
    format!("{val}th")
}

fn nth_pair(tens: u8, last: u8) -> &'static str {
    match (tens, last) {
        (1, 1..=3) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    }
}

fn nth(digits: &str) -> &'static str {
    let mut rev = digits.bytes().rev();
    let last = rev.next().unwrap_or(b'0').wrapping_sub(b'0');
    let tens = rev.next().unwrap_or(b'0').wrapping_sub(b'0');
    nth_pair(tens, last)
}

/// Append an English ordinal suffix to `shown` (`whole` is true for an `int`).
pub fn ordinal(shown: &str, whole: bool) -> Answer<String> {
    if !plain(shown) {
        return Err(Declined);
    }
    let bytes = shown.as_bytes();
    let starts_num = match (bytes.first(), bytes.get(1)) {
        (Some(b), _) if b.is_ascii_digit() => true,
        (Some(b'-'), Some(b)) if b.is_ascii_digit() => true,
        _ => false,
    };
    if !starts_num {
        return Ok(sub_ord(shown));
    }
    let body = shown.strip_prefix('-').unwrap_or(shown);
    if body.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(format!("{shown}{}", nth(body)));
    }
    if whole {
        return Err(Declined);
    }
    let Some((before, after)) = body.split_once('.') else {
        return Err(Declined);
    };
    if before.is_empty()
        || !before.bytes().all(|b| b.is_ascii_digit())
        || !after.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(Declined);
    }
    let post = if after.is_empty() {
        nth(before)
    } else if after.bytes().any(|b| b != b'0') {
        let last = after.bytes().next_back().unwrap_or(b'0').wrapping_sub(b'0');
        nth_pair(0, last)
    } else if nth(before) == "th" {
        "th"
    } else {
        return Err(Declined);
    };
    Ok(format!("{shown}{post}"))
}
