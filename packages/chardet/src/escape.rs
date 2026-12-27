//! Encodings that switch between character sets: ISO-2022, HZ and UTF-7.

mod utf7;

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

/// Finds an encoding by its escape sequences.
pub fn detect(host: &Host, data: &[u8], counts: &Counts) -> PyResult<Option<Found>> {
    if counts.has(ESCAPE)
        && counts.high() == 0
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
        && utf7::has_characters(data, &starts, end)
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

/// The character sets that escape sequences switch to.
#[derive(Default)]
struct Designations {
    newest: bool,
    kana: bool,
    japanese: bool,
    korean: bool,
    chinese: bool,
    syllables: bool,
    second: bool,
    is_second_used: bool,
}

impl Designations {
    fn of(data: &[u8]) -> Self {
        let mut found = Self::default();
        for (index, _) in data.iter().enumerate().filter(|(_, it)| **it == ESCAPE) {
            match data[index + 1..] {
                [b'$', b'(', b'O' | b'P' | b'Q', ..] => found.newest = true,
                [b'(', b'I', ..] => found.kana = true,
                [b'$', b'B' | b'@', ..] | [b'(', b'J', ..] | [b'$', b'(', b'D', ..] => {
                    found.japanese = true;
                }
                [b'$', b')', b'C', ..] => found.korean = true,
                [b'$', b'A', ..] | [b'$', b'(', b'A', ..] => found.chinese = true,
                [b'$', b'(', b'C', ..] => found.syllables = true,
                [b'.', b'A' | b'F', ..] => found.second = true,
                [b'N', ..] => found.is_second_used = true,
                _ => {}
            }
        }
        found
    }
}

fn iso_2022(data: &[u8], counts: &Counts) -> Option<(Id, &'static str)> {
    let found = Designations::of(data);
    if found.newest {
        Some((JP_2004, "ja"))
    } else if found.kana || found.japanese && counts.has(0x0E) && counts.has(0x0F) {
        Some((JP_EXT, "ja"))
    } else if found.japanese {
        Some((JP_2, "ja"))
    } else if found.korean {
        Some((KR, "ko"))
    } else if found.chinese != found.syllables {
        Some((JP_2, if found.chinese { "zh" } else { "ko" }))
    } else {
        let is_used = found.chinese || found.second && found.is_second_used;
        is_used.then_some((JP_2, "ja"))
    }
}

fn has_hz(data: &[u8], starts: &Range<usize>, end: usize) -> bool {
    let mut position = 0;
    while let Some(open) = find(data, b"~{", position).filter(|open| starts.contains(open)) {
        let tildes = data[position..open].iter().rev();
        if tildes.take_while(|byte| **byte == b'~').count() % 2 == 1 {
            position = open + 2;
            continue;
        }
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
