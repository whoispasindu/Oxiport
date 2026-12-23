//! Encodings that switch between character sets: ISO-2022, HZ and UTF-7.

use std::ops::Range;

use pyo3::PyResult;

use crate::bytes::{Counts, find};
use crate::found::{CERTAIN, Found};
use crate::host::Host;
use crate::pipeline::EVIDENCE;
use crate::tables::{Id, LANGUAGES};

const JP_2004: Id = Id::named("iso2022_jp_2004");
const JP_EXT: Id = Id::named("iso2022_jp_ext");
const JP_2: Id = Id::named("iso2022_jp_2");
const KR: Id = Id::named("iso2022_kr");
const HZ: Id = Id::named("hz");
const UTF_7: Id = Id::named("utf-7");

const ESCAPE: u8 = 0x1B;
const EMBEDDED_RUN: usize = 4;

/// Finds an encoding by its escape sequences.
pub fn detect(host: &Host, data: &[u8], counts: &Counts) -> PyResult<Option<Found>> {
    if counts.has(ESCAPE)
        && let Some((encoding, language)) = iso_2022(data, counts)
        && host.decodes(encoding)?
    {
        return Ok(Some(answer(encoding, Some(language))));
    }
    let starts = 0..data.len().min(EVIDENCE);
    let end = data.len().min(EVIDENCE * 2);
    if counts.has(b'~') && has_hz(data, &starts, end) && host.decodes(HZ)? {
        return Ok(Some(answer(HZ, Some("zh"))));
    }
    if counts.has(b'+')
        && counts.high() == 0
        && has_utf7(data, &starts, end)
        && host.decodes(UTF_7)?
    {
        return Ok(Some(answer(UTF_7, None)));
    }
    Ok(None)
}

fn answer(encoding: Id, language: Option<&str>) -> Found {
    let place = |name: &str| LANGUAGES.iter().position(|it| *it == name);
    Found {
        language: language.and_then(place).map(|index| index as u8),
        ..Found::new(encoding, CERTAIN)
    }
}

fn iso_2022(data: &[u8], counts: &Counts) -> Option<(Id, &'static str)> {
    let (mut newest, mut kana, mut japanese, mut korean) = (false, false, false, false);
    for (index, _) in data.iter().enumerate().filter(|(_, it)| **it == ESCAPE) {
        match data[index + 1..] {
            [b'$', b'(', b'O' | b'P' | b'Q', ..] => newest = true,
            [b'(', b'I', ..] => kana = true,
            [b'$', b'B' | b'@', ..] | [b'(', b'J', ..] | [b'$', b'(', b'D', ..] => japanese = true,
            [b'$', b')', b'C', ..] => korean = true,
            _ => {}
        }
    }
    if newest {
        Some((JP_2004, "ja"))
    } else if kana || japanese && counts.has(0x0E) && counts.has(0x0F) {
        Some((JP_EXT, "ja"))
    } else if japanese {
        Some((JP_2, "ja"))
    } else {
        korean.then_some((KR, "ko"))
    }
}

fn has_hz(data: &[u8], starts: &Range<usize>, end: usize) -> bool {
    let mut position = 0;
    while let Some(open) = find(data, b"~{", position).filter(|open| starts.contains(open)) {
        let Some(close) = find(&data[..end], b"~}", open + 2) else {
            return false;
        };
        let region = &data[open + 2..close];
        if region.len() >= 2
            && region.len().is_multiple_of(2)
            && region.iter().all(u8::is_ascii_graphic)
        {
            return true;
        }
        position = close + 2;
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

fn has_utf7(data: &[u8], starts: &Range<usize>, end: usize) -> bool {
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
        if is_embedded(&data[..plus]) {
            position = start;
            continue;
        }
        let stop = if start < end {
            run(start, end, is_base64)
        } else {
            start
        };
        let is_cut = stop == end && data.get(stop).is_some_and(|byte| is_base64(*byte));
        if !is_cut && is_utf7(&data[start..stop]) {
            return true;
        }
        position = stop;
    }
    false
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

/// Whether Base64 has whole UTF-16 characters that are likely in a text.
fn is_utf7(encoded: &[u8]) -> bool {
    if encoded.len() < 3 || !encoded.iter().any(u8::is_ascii_uppercase) {
        return false;
    }
    let (mut buffer, mut bits) = (0u32, 0);
    let mut is_high = false;
    let mut last = 0;
    let mut count = 0;
    for value in encoded.iter().filter_map(|byte| base64(*byte)) {
        buffer = buffer << 6 | value;
        bits += 6;
        if bits >= 16 {
            bits -= 16;
            last = buffer >> bits & 0xFFFF;
            count += 1;
            let is_low = matches!(last, 0xDC00..=0xDFFF);
            if is_low != is_high {
                return false;
            }
            is_high = matches!(last, 0xD800..=0xDBFF);
        }
    }
    let is_filled = buffer & ((1 << bits) - 1) & 0x3F == 0;
    !is_high && is_filled && (count != 1 || is_likely(last))
}

fn is_likely(unit: u32) -> bool {
    matches!(
        unit,
        0x80..=0x7FF
            | 0xE00..=0xFFF
            | 0x2000..=0x2BFF
            | 0x3000..=0x30FF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7A3
            | 0xFF00..=0xFFEF
    )
}
