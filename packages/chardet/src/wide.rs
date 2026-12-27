//! UTF-16 and UTF-32.

use pyo3::PyResult;

use crate::bytes::{Counts, is_plain};
use crate::found::{CERTAIN, Found};
use crate::host::Host;
use crate::plain;
use crate::tables::Id;

static CATEGORIES: &[u8] = include_bytes!("tables/categories.bin");

const SAMPLE: usize = 4096;
const MIN_UTF16: usize = 10;
const MIN_UTF32: usize = 16;
const MIN_ZEROS: f64 = 0.03;
const MAX_SEPARATORS: f64 = 0.75;
const MIN_PRINTABLE: f64 = 0.7;
const MIN_QUALITY: f64 = 0.5;
const TIE: f64 = 0.05;
const LOOKED_AT: usize = 500;

/// The width and the order of the bytes of a character.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Wide {
    width: usize,
    is_little: bool,
}

const ENCODINGS: [(Id, Wide); 4] = [
    (Id::named("utf-16-le"), Wide::new(2, true)),
    (Id::named("utf-16-be"), Wide::new(2, false)),
    (Id::named("utf-32-le"), Wide::new(4, true)),
    (Id::named("utf-32-be"), Wide::new(4, false)),
];

impl Wide {
    pub const fn new(width: usize, is_little: bool) -> Self {
        Self { width, is_little }
    }

    pub fn of(encoding: Id) -> Option<Self> {
        let found = ENCODINGS.iter().find(|(id, _)| *id == encoding)?;
        Some(found.1)
    }

    fn id(self) -> Option<Id> {
        let found = ENCODINGS.iter().find(|(_, wide)| *wide == self)?;
        Some(found.0)
    }

    /// Reads characters. What is no character is an error, also an unfinished one at the end.
    fn read(self, data: &[u8]) -> impl Iterator<Item = Result<char, usize>> {
        let mut position = 0;
        std::iter::from_fn(move || {
            let rest = data.get(position..).filter(|rest| !rest.is_empty())?;
            let (found, length) = self.first(rest);
            position += length;
            Some(found.ok_or(rest.len()))
        })
    }

    fn unit(self, rest: &[u8]) -> Option<u32> {
        let mut bytes = [0; 4];
        let part = rest.get(..self.width)?;
        bytes[..self.width].copy_from_slice(part);
        if !self.is_little {
            bytes[..self.width].reverse();
        }
        Some(u32::from_le_bytes(bytes))
    }

    fn first(self, rest: &[u8]) -> (Option<char>, usize) {
        let Some(unit) = self.unit(rest) else {
            return (None, rest.len());
        };
        if self.width == 2
            && matches!(unit, 0xD800..=0xDBFF)
            && let Some(second @ 0xDC00..=0xDFFF) = self.unit(&rest[2..])
        {
            let both = 0x1_0000 + ((unit - 0xD800) << 10) + (second - 0xDC00);
            return (char::from_u32(both), 4);
        }
        (char::from_u32(unit), self.width)
    }

    /// Whether the bytes can be decoded, except for an unfinished character at the end.
    pub fn can_decode(self, data: &[u8]) -> bool {
        let error = self.read(data).find_map(Result::err);
        error.is_none_or(|left| self.is_unfinished(&data[data.len() - left..]))
    }

    fn is_unfinished(self, rest: &[u8]) -> bool {
        rest.len() < self.width
            || self.width == 2 && rest.len() < 4 && matches!(self.unit(rest), Some(0xD800..=0xDBFF))
    }

    /// Returns the bytes as UTF-8 if everything can be decoded.
    pub fn to_utf8(self, data: &[u8]) -> Option<Vec<u8>> {
        let text: Result<String, usize> = self.read(data).collect();
        text.ok().map(String::into_bytes)
    }

    /// Returns the first characters if everything can be decoded, except for an unfinished one at the end.
    fn text(self, data: &[u8]) -> Option<Vec<char>> {
        let mut text = Vec::with_capacity(LOOKED_AT);
        for character in self.read(data) {
            match character {
                Ok(character) if text.len() < LOOKED_AT => text.push(character),
                Ok(_) => {}
                Err(left) if self.is_unfinished(&data[data.len() - left..]) => break,
                Err(_) => return None,
            }
        }
        Some(text)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Other,
    Letter,
    Mark,
    Space,
    Separator,
    Control,
    Format,
}

/// Returns the group of a character. Python tells it for characters that some versions of Python do not know.
fn group(host: &Host, character: char) -> PyResult<Group> {
    let start = |index: usize| {
        let entry = &CATEGORIES[index * 4..index * 4 + 3];
        u32::from_le_bytes([entry[0], entry[1], entry[2], 0])
    };
    let (mut low, mut high) = (0, CATEGORIES.len() / 4);
    while high - low > 1 {
        let middle = low.midpoint(high);
        if start(middle) <= character as u32 {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok(match CATEGORIES[low * 4 + 3] {
        0 => Group::Other,
        1 => Group::Letter,
        2 => Group::Mark,
        3 => Group::Space,
        4 => Group::Separator,
        5 => Group::Control,
        7 => Group::Format,
        _ => match host.category(character)?.as_bytes() {
            [b'L', ..] => Group::Letter,
            [b'M', ..] => Group::Mark,
            b"Cf" => Group::Format,
            [b'C', ..] => Group::Control,
            b"Zs" => Group::Space,
            [b'Z', ..] => Group::Separator,
            _ => Group::Other,
        },
    })
}

fn is_line_space(character: char) -> bool {
    matches!(character, '\n' | '\r' | '\t')
}

/// Returns the share of characters that can be printed, and how much the characters look like text.
fn qualities(host: &Host, text: &[char]) -> PyResult<(f64, f64)> {
    if text.is_empty() {
        return Ok((0.0, -1.0));
    }
    let (mut printable, mut letters, mut latin) = (0, 0, 0);
    let (mut marks, mut spaces, mut controls) = (0, 0, 0);
    for &character in text {
        let group = group(host, character)?;
        let is_space = is_line_space(character);
        let is_printed = matches!(group, Group::Other | Group::Letter | Group::Mark);
        printable += usize::from(is_printed || is_space || character == ' ');
        match group {
            Group::Letter => {
                letters += 1;
                latin += usize::from(character.is_ascii());
            }
            Group::Mark => marks += 1,
            _ if group == Group::Space || is_space => spaces += 1,
            Group::Control | Group::Format => controls += 1,
            _ => {}
        }
    }
    let share = |count: usize| count as f64 / text.len() as f64;
    let quality = if share(controls) > 0.1 || share(marks) > 0.2 {
        -1.0
    } else {
        let bonus = if text.len() > 20 && spaces > 0 {
            0.1
        } else {
            0.0
        };
        share(letters) + share(latin) * 0.5 + bonus
    };
    Ok((share(printable), quality))
}

/// Looks for the zeros that UTF-16 and UTF-32 have in Latin text.
pub fn detect(host: &Host, data: &[u8], counts: &Counts) -> PyResult<Option<Found>> {
    let sample = &data[..data.len().min(SAMPLE)];
    if sample.len() < MIN_UTF16 || !counts.has(0) {
        return Ok(None);
    }
    let wide = match utf32(host, sample)? {
        Some(wide) => Some(wide),
        None => utf16(host, &sample[..sample.len() & !1])?,
    };
    Ok(wide
        .and_then(Wide::id)
        .map(|encoding| Found::new(encoding, CERTAIN)))
}

/// Counts the zeros at a place in every character.
fn zeros(data: &[u8], width: usize, place: usize) -> usize {
    data.chunks_exact(width)
        .filter(|unit| unit[place] == 0)
        .count()
}

fn utf32(host: &Host, sample: &[u8]) -> PyResult<Option<Wide>> {
    let data = &sample[..sample.len() & !3];
    if data.len() < MIN_UTF32 {
        return Ok(None);
    }
    let count = data.len() / 4;
    for (is_little, first, second) in [(false, 0, 1), (true, 3, 2)] {
        let wide = Wide::new(4, is_little);
        if zeros(data, 4, first) == count
            && zeros(data, 4, second) as f64 / count as f64 > 0.5
            && let Some(text) = wide.text(data)
            && qualities(host, &text)?.0 > MIN_PRINTABLE
        {
            return Ok(Some(wide));
        }
    }
    Ok(None)
}

/// Whether zeros separate parts of ASCII or UTF-8 text.
fn is_separated(data: &[u8], share: f64) -> bool {
    let is_ascii = data.iter().all(|byte| *byte == 0 || is_plain(byte));
    share < MAX_SEPARATORS && (is_ascii || plain::utf8(data).1.is_some())
}

/// Whether a text has spaces or punctuation that text with the wrong order of bytes rarely has.
fn has_marker(text: &[char]) -> bool {
    text.iter()
        .any(|it| " \t\n\r!\"'(),-./:;<=>?".contains(*it))
}

/// Whether more than a tenth of a text are control characters or have no meaning.
fn has_many_controls(host: &Host, text: &[char]) -> PyResult<bool> {
    let mut controls = 0;
    for &character in text.iter().filter(|it| !is_line_space(**it)) {
        controls += usize::from(group(host, character)? == Group::Control);
    }
    Ok(controls as f64 > 0.1 * text.len() as f64)
}

fn utf16(host: &Host, data: &[u8]) -> PyResult<Option<Wide>> {
    let side = |is_little: bool| {
        let share = zeros(data, 2, usize::from(is_little)) as f64 / (data.len() / 2) as f64;
        let is_likely = share >= MIN_ZEROS && !is_separated(data, share);
        (Wide::new(2, is_little), share, is_likely)
    };
    let mut sides = [side(true), side(false)];
    if !sides.iter().any(|side| side.2) {
        return Ok(None);
    }
    if sides[1].1 > sides[0].1 {
        sides.reverse();
    }
    let mut is_decoded = false;
    let mut readings = Vec::with_capacity(2);
    for (wide, _, is_likely) in sides {
        let Some(text) = wide.text(data) else {
            continue;
        };
        is_decoded |= is_likely;
        let (printable, quality) = qualities(host, &text)?;
        if printable > MIN_PRINTABLE {
            readings.push((wide, is_likely, quality, text));
        }
    }
    let mut marked = readings.iter().filter(|reading| has_marker(&reading.3));
    if let (Some(only), None) = (marked.next(), marked.next())
        && !has_many_controls(host, &only.3)?
    {
        let wide = only.0;
        readings.retain(|reading| reading.0 == wide);
    }
    let viable = readings.len();
    let mut best: Option<(Wide, bool)> = None;
    let mut quality = -2.0;
    for (index, (wide, is_likely, value, _)) in readings.into_iter().enumerate() {
        if value > quality + if index > 0 { TIE } else { 0.0 } {
            quality = value;
            best = Some((wide, is_likely));
        }
    }
    Ok(best.and_then(|(wide, is_likely)| {
        let is_text = quality >= MIN_QUALITY;
        let is_accepted = if is_likely {
            viable == 1 || is_text
        } else {
            is_decoded && is_text
        };
        is_accepted.then_some(wide)
    }))
}
