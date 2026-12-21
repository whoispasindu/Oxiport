//! Numbers.

use super::source::Source;
use crate::chars::{is_decimal, is_letter};
use crate::kind::Kind;

/// The number that starts here, perhaps with a minus sign.
pub fn number(source: Source<'_>, pos: usize) -> Option<(usize, Kind)> {
    let start = pos + usize::from(source.byte(pos) == Some(b'-'));
    let whole = source.run(start, is_decimal);
    if let Some(end) = hexadecimal(source, start) {
        return Some((end, Kind::Hexadecimal));
    }
    if let Some(end) = float(source, start, whole) {
        return Some((end, Kind::Float));
    }
    let end = before_letter(source, start, whole)?;
    (end > start).then_some((end, Kind::Integer))
}

fn hexadecimal(source: Source<'_>, start: usize) -> Option<usize> {
    let digits = start + 2;
    if !matches!(source.slice(start, digits), "0x" | "0X") {
        return None;
    }
    let end = source.run(digits, |ch| is_decimal(ch) || ch.is_ascii_hexdigit());
    (end > digits).then_some(end)
}

fn float(source: Source<'_>, start: usize, whole: usize) -> Option<usize> {
    let has_whole = whole > start;
    let dot = source.byte(whole) == Some(b'.');
    let fraction = whole + 1;
    let end = if dot {
        source.run(fraction, is_decimal)
    } else {
        whole
    };
    if has_whole
        && (!dot || end > fraction)
        && let Some(end) = exponent(source, end)
    {
        return Some(end);
    }
    if !dot || !has_whole && end == fraction {
        return None;
    }
    let end = before_letter(source, fraction, end)?;
    (has_whole || end > fraction).then_some(end)
}

fn exponent(source: Source<'_>, pos: usize) -> Option<usize> {
    if !matches!(source.byte(pos), Some(b'e' | b'E')) {
        return None;
    }
    let start = pos + 1 + usize::from(source.byte(pos + 1) == Some(b'-'));
    let end = source.run(start, is_decimal);
    (end > start).then_some(end)
}

/// The end of some digits, without the last one if a letter follows it.
fn before_letter(source: Source<'_>, start: usize, end: usize) -> Option<usize> {
    if !source.at(end).is_some_and(|ch| ch == '_' || is_letter(ch)) {
        return Some(end);
    }
    let last = source.slice(start, end).chars().next_back()?;
    Some(end - last.len_utf8())
}
