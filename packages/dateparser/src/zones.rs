//! Timezone detection and removal matching `timezone_parser._find_tz` and
//! `pop_tz_offset_from_string`.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

use crate::chars::{Chars, Text, text_of, with_chars};
use crate::stop::{Step, Stop};

const MAX_EXTRA_TZ: usize = 2;

type RawOffsets = Vec<(Vec<String>, String, i64)>;
type RawNames = Vec<(String, i64)>;

static ZONES: PyOnceLock<Option<Zones>> = PyOnceLock::new();

/// A recognized timezone name and its fixed UTC offset in seconds.
pub struct Zone {
    /// Original timezone name as stored in `timezones.timezone_info_list`.
    pub name: String,
    /// UTC offset in seconds.
    pub offset: i64,
}

/// Match returned by [`Zones::find`], using the same span as `_find_tz`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hit {
    /// Inclusive start character index.
    pub start: usize,
    /// Exclusive end character index.
    pub stop: usize,
    /// Index into [`Zones::zone`].
    pub zone: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Prefix {
    None,
    Utc,
    Gmt,
    UtcOrGmt,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Colon {
    None,
    Required,
    Optional,
}

struct OffsetVariant {
    prefix: Prefix,
    needs_space: bool,
    sign: char,
    hours: [char; 2],
    hours_len: usize,
    colon: Colon,
    minutes: Option<[char; 2]>,
    open_end: bool,
    zone: usize,
}

/// Compiled offset and abbreviation timezone tables.
///
/// For `offsets` variants ending in `.*`, Python's `regex.REVERSE` makes `.*`
/// match greedily from the end backwards, so the smallest `s >= 1` where the
/// variant prefix matches starting at `s` wins (span `(s - 1, text.len())`).
pub struct Zones {
    zones: Vec<Zone>,
    offset_variants: Vec<OffsetVariant>,
    name_map: HashMap<Text, usize>,
}

impl Zones {
    /// Builds a `Zones` matcher from plain offset variants and abbreviation names.
    pub fn new(offsets: RawOffsets, names: RawNames) -> Option<Zones> {
        let mut zones = Vec::with_capacity(offsets.len() + names.len());
        let mut offset_variants = Vec::new();
        for (variants, name, offset) in offsets {
            let zone_idx = zones.len();
            zones.push(Zone { name, offset });
            for variant in variants {
                offset_variants.push(parse_offset_variant(&variant, zone_idx)?);
            }
        }
        let mut name_map = HashMap::with_capacity(names.len());
        for (name, offset) in names {
            let folded = fold_name(&name)?;
            let zone_idx = zones.len();
            zones.push(Zone { name, offset });
            name_map.entry(folded).or_insert(zone_idx);
        }
        Some(Zones {
            zones,
            offset_variants,
            name_map,
        })
    }

    /// Finds the highest-precedence timezone token in `text`.
    pub fn find(&self, chars: &Chars, text: &[char]) -> Step<Option<Hit>> {
        if text.contains(&'\n') {
            return Err(Stop::Decline);
        }
        if let Some(hit) = self.find_offset(chars, text) {
            return Ok(Some(hit));
        }
        Ok(self.find_name(chars, text))
    }

    /// Returns the timezone entry for an index produced by [`Zones::find`].
    pub fn zone(&self, index: usize) -> Option<&Zone> {
        self.zones.get(index)
    }

    /// Removes the first timezone token and up to two equivalent trailing ones.
    pub fn pop(&self, chars: &Chars, text: &[char]) -> Step<(Text, Option<usize>)> {
        let Some((mut out, first_zone)) = self.search_and_pop(chars, text)? else {
            return Ok((text.to_vec(), None));
        };
        let first_offset = self.zone(first_zone).map(|z| z.offset);
        for _ in 0..MAX_EXTRA_TZ {
            let trimmed_len = rstrip_len(chars, &out);
            let trimmed = out.get(..trimmed_len).unwrap_or(&[]);
            let Some((next_out, extra_zone)) = self.search_and_pop(chars, trimmed)? else {
                break;
            };
            if self.zone(extra_zone).map(|z| z.offset) != first_offset {
                break;
            }
            out = next_out;
        }
        Ok((out, Some(first_zone)))
    }

    fn search_and_pop(&self, chars: &Chars, text: &[char]) -> Step<Option<(Text, usize)>> {
        let Some(hit) = self.find(chars, text)? else {
            return Ok(None);
        };
        let glued = hit.stop < text.len()
            && hit
                .stop
                .checked_sub(1)
                .and_then(|i| text.get(i))
                .is_some_and(|&c| chars.is_alpha(c));
        let head = text.get(..hit.start + 1).unwrap_or(&[]);
        let tail = text.get(hit.stop..).unwrap_or(&[]);
        let mut out = Vec::with_capacity(head.len() + usize::from(glued) + tail.len());
        out.extend_from_slice(head);
        if glued {
            out.push(' ');
        }
        out.extend_from_slice(tail);
        Ok(Some((out, hit.zone)))
    }

    fn find_offset(&self, chars: &Chars, text: &[char]) -> Option<Hit> {
        if !has_signed_digit(text) {
            return None;
        }
        let has_prefix_letter = text.iter().any(|&c| matches!(chars.fold(c), 'u' | 'g'));
        for variant in &self.offset_variants {
            if variant.prefix != Prefix::None && !has_prefix_letter {
                continue;
            }
            if let Some(start) = match_offset_variant(variant, chars, text) {
                return Some(Hit {
                    start,
                    stop: text.len(),
                    zone: variant.zone,
                });
            }
        }
        None
    }

    fn find_name(&self, chars: &Chars, text: &[char]) -> Option<Hit> {
        let mut best: Option<(usize, Hit)> = None;
        let mut folded = Vec::new();
        let mut p = 0;
        while let Some(&c) = text.get(p) {
            if !is_name_boundary(chars, c) {
                p += 1;
                continue;
            }
            let mut q = p + 1;
            folded.clear();
            while let Some(&ch) = text.get(q) {
                if !chars.is_word(ch) || chars.is_digit(ch) || ch == '_' {
                    break;
                }
                folded.push(if ch == 'ı' { 'i' } else { chars.fold(ch) });
                q += 1;
            }
            if !folded.is_empty()
                && let Some(&zone) = self.name_map.get(&folded)
                && let Some(stop) = name_match_stop(chars, text, q)
                && best.is_none_or(|(idx, _)| zone < idx)
            {
                best = Some((
                    zone,
                    Hit {
                        start: p,
                        stop,
                        zone,
                    },
                ));
            }
            p = q;
        }
        best.map(|(_, hit)| hit)
    }
}

/// The zones of `oxiport_dateparser.timezones`, built once from `oxiport_dateparser._zones.describe()`.
pub fn zones(py: Python<'_>) -> Step<&'static Zones> {
    if ZONES.get(py).is_none() {
        let loaded = load_zones(py)?;
        ZONES.get_or_init(py, || loaded);
    }
    ZONES.get(py).and_then(Option::as_ref).ok_or(Stop::Decline)
}

fn load_zones(py: Python<'_>) -> PyResult<Option<Zones>> {
    let module = py.import("oxiport_dateparser._zones")?;
    let raw = module.call_method0("describe")?;
    if raw.is_none() {
        return Ok(None);
    }
    let (offsets, names): (RawOffsets, RawNames) = raw.extract()?;
    let texts: Vec<Text> = names.iter().map(|(n, _)| text_of(n)).collect();
    let refs: Vec<&[char]> = texts.iter().map(Vec::as_slice).collect();
    match with_chars(py, &refs, |_| Ok(())) {
        Ok(()) => Ok(Zones::new(offsets, names)),
        Err(Stop::Decline) => Ok(None),
        Err(Stop::Raise(err)) => Err(err),
    }
}

fn parse_offset_variant(raw: &str, zone: usize) -> Option<OffsetVariant> {
    let (s, needs_space) = match raw.strip_prefix(r"(?<=\s)") {
        Some(rest) => (rest, true),
        None => (raw, false),
    };
    let (s, prefix) = take_prefix(s);
    if needs_space && prefix != Prefix::None {
        return None;
    }
    let (s, open_end) = match s.strip_suffix(".*") {
        Some(rest) => (rest, true),
        None => (s, false),
    };
    let (s, sign) = if let Some(rest) = s.strip_prefix(r"\+") {
        (rest, '+')
    } else {
        (s.strip_prefix(r"\-")?, '-')
    };
    let (s, hours, hours_len) = take_hours(s)?;
    let (colon, minutes) = take_minutes(s)?;
    Some(OffsetVariant {
        prefix,
        needs_space,
        sign,
        hours,
        hours_len,
        colon,
        minutes,
        open_end,
        zone,
    })
}

fn take_prefix(s: &str) -> (&str, Prefix) {
    if let Some(rest) = s.strip_prefix("(?:UTC|GMT)") {
        (rest, Prefix::UtcOrGmt)
    } else if let Some(rest) = s.strip_prefix("UTC") {
        (rest, Prefix::Utc)
    } else if let Some(rest) = s.strip_prefix("GMT") {
        (rest, Prefix::Gmt)
    } else {
        (s, Prefix::None)
    }
}

fn take_hours(s: &str) -> Option<(&str, [char; 2], usize)> {
    let mut iter = s.char_indices();
    let (_, h0) = iter.next()?;
    if !h0.is_ascii_digit() {
        return None;
    }
    if let Some((idx, h1)) = iter.next() {
        if h1.is_ascii_digit() {
            let rest = s.get(idx + 1..)?;
            return Some((rest, [h0, h1], 2));
        }
        let rest = s.get(idx..)?;
        return Some((rest, [h0, '0'], 1));
    }
    Some(("", [h0, '0'], 1))
}

fn take_minutes(s: &str) -> Option<(Colon, Option<[char; 2]>)> {
    if s.is_empty() {
        return Some((Colon::None, None));
    }
    let (rest, colon) = if let Some(r) = s.strip_prefix(":?") {
        (r, Colon::Optional)
    } else if let Some(r) = s.strip_prefix(':') {
        (r, Colon::Required)
    } else {
        (s, Colon::None)
    };
    let mut chars = rest.chars();
    let m0 = chars.next()?;
    let m1 = chars.next()?;
    if chars.next().is_some() || !m0.is_ascii_digit() || !m1.is_ascii_digit() {
        return None;
    }
    Some((colon, Some([m0, m1])))
}

fn fold_name(name: &str) -> Option<Text> {
    if name.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(name.len());
    for c in name.chars() {
        if !c.is_alphabetic() {
            return None;
        }
        let mut lower = c.to_lowercase();
        let first = lower.next()?;
        if lower.next().is_some() {
            return None;
        }
        out.push(if first == 'ς' { 'σ' } else { first });
    }
    Some(out)
}

fn has_signed_digit(text: &[char]) -> bool {
    let mut i = 0;
    while i + 1 < text.len() {
        if matches!(text.get(i), Some('+' | '-'))
            && text.get(i + 1).is_some_and(char::is_ascii_digit)
        {
            return true;
        }
        i += 1;
    }
    false
}

fn match_offset_variant(variant: &OffsetVariant, chars: &Chars, text: &[char]) -> Option<usize> {
    let min_len = variant_min_len(variant);
    if !variant.open_end {
        if variant.colon != Colon::Optional {
            let s = text.len().checked_sub(min_len)?;
            if s < 1
                || (variant.needs_space && !text.get(s - 1).is_some_and(|&c| chars.is_space(c)))
            {
                return None;
            }
            return (variant_match_end(variant, chars, text, s) == Some(text.len()))
                .then_some(s - 1);
        }
        for len in [min_len + 1, min_len] {
            if let Some(s) = text.len().checked_sub(len)
                && s >= 1
                && (!variant.needs_space || text.get(s - 1).is_some_and(|&c| chars.is_space(c)))
                && variant_match_end(variant, chars, text, s) == Some(text.len())
            {
                return Some(s - 1);
            }
        }
        return None;
    }
    let last_s = text.len().checked_sub(min_len)?;
    for s in 1..=last_s {
        if variant.needs_space && !text.get(s - 1).is_some_and(|&c| chars.is_space(c)) {
            continue;
        }
        if variant_match_end(variant, chars, text, s).is_some() {
            return Some(s - 1);
        }
    }
    None
}

fn variant_min_len(variant: &OffsetVariant) -> usize {
    let prefix_len = if variant.prefix == Prefix::None { 0 } else { 3 };
    let colon_len = usize::from(variant.colon == Colon::Required);
    let min_len = if variant.minutes.is_some() { 2 } else { 0 };
    prefix_len + 1 + variant.hours_len + colon_len + min_len
}

fn variant_match_end(
    variant: &OffsetVariant,
    chars: &Chars,
    text: &[char],
    start: usize,
) -> Option<usize> {
    let mut i = match_prefix(variant.prefix, chars, text, start)?;
    if text.get(i) != Some(&variant.sign) {
        return None;
    }
    i += 1;
    let h0 = variant.hours.first()?;
    if text.get(i) != Some(h0) {
        return None;
    }
    i += 1;
    if variant.hours_len == 2 {
        let h1 = variant.hours.get(1)?;
        if text.get(i) != Some(h1) {
            return None;
        }
        i += 1;
    }
    match variant.colon {
        Colon::Required => {
            if text.get(i) != Some(&':') {
                return None;
            }
            i += 1;
        }
        Colon::Optional => {
            if text.get(i) == Some(&':') {
                i += 1;
            }
        }
        Colon::None => {}
    }
    if let Some(mins) = variant.minutes {
        if text.get(i) != mins.first() || text.get(i + 1) != mins.get(1) {
            return None;
        }
        i += 2;
    }
    Some(i)
}

fn match_prefix(prefix: Prefix, chars: &Chars, text: &[char], start: usize) -> Option<usize> {
    match prefix {
        Prefix::None => Some(start),
        Prefix::Utc => chars
            .starts_with(text.get(start..).unwrap_or(&[]), "utc")
            .then_some(start + 3),
        Prefix::Gmt => chars
            .starts_with(text.get(start..).unwrap_or(&[]), "gmt")
            .then_some(start + 3),
        Prefix::UtcOrGmt => {
            if chars.starts_with(text.get(start..).unwrap_or(&[]), "utc")
                || chars.starts_with(text.get(start..).unwrap_or(&[]), "gmt")
            {
                Some(start + 3)
            } else {
                None
            }
        }
    }
}

fn is_name_boundary(chars: &Chars, c: char) -> bool {
    !chars.is_word(c) || chars.is_digit(c) || c == '_'
}

fn name_match_stop(chars: &Chars, text: &[char], after_name: usize) -> Option<usize> {
    let Some(&next) = text.get(after_name) else {
        return Some(after_name);
    };
    if !chars.is_word(next) {
        Some(after_name + 1)
    } else if chars.is_digit(next) {
        Some(after_name)
    } else {
        None
    }
}

fn rstrip_len(chars: &Chars, text: &[char]) -> usize {
    let mut end = text.len();
    while end > 0 && text.get(end - 1).is_some_and(|&c| chars.is_space(c)) {
        end -= 1;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::{Hit, Zones};
    use crate::chars::{Chars, string_of, text_of};
    use crate::stop::Stop;

    fn sample_zones() -> Option<Zones> {
        let offsets = vec![
            (
                vec![
                    r"UTC\-12:00".to_owned(),
                    r"(?:UTC|GMT)\-12".to_owned(),
                    r"(?:UTC|GMT)\-12:?00.*".to_owned(),
                    r"(?<=\s)\-12".to_owned(),
                    r"\-12:00".to_owned(),
                    r"\-1200".to_owned(),
                    r"GMT\-12:00".to_owned(),
                ],
                r"UTC\-12:00".to_owned(),
                -43200,
            ),
            (
                vec![
                    r"UTC\+05:30".to_owned(),
                    r"(?:UTC|GMT)\+5:30".to_owned(),
                    r"\+05:30".to_owned(),
                ],
                r"UTC\+05:30".to_owned(),
                19800,
            ),
        ];
        let names = vec![
            ("CDT".to_owned(), -18000),
            ("EDT".to_owned(), -14400),
            ("EST".to_owned(), -18000),
            ("WIB".to_owned(), 25200),
        ];
        Zones::new(offsets, names)
    }

    #[test]
    fn offset_variants_and_precedence() {
        let chars = Chars::ascii();
        let zones = sample_zones();
        let hit = zones
            .as_ref()
            .and_then(|z| z.find(&chars, &text_of("2020-01-01 -12")).ok()?);
        assert_eq!(
            hit,
            Some(Hit {
                start: 10,
                stop: 14,
                zone: 0,
            })
        );
        let no_hit = zones
            .as_ref()
            .and_then(|z| z.find(&chars, &text_of("2020-01-01-12")).ok());
        assert_eq!(no_hit, Some(None));
        let open_hit = zones
            .as_ref()
            .and_then(|z| z.find(&chars, &text_of("x utc-12:00 foo gmt+5:30")).ok()?);
        assert_eq!(
            open_hit,
            Some(Hit {
                start: 1,
                stop: 24,
                zone: 0,
            })
        );
        let newline = zones
            .as_ref()
            .map(|z| z.find(&chars, &text_of("2020-01-01\nUTC-12:00")));
        assert!(matches!(newline, Some(Err(Stop::Decline))));
    }

    #[test]
    fn name_overlap_and_pop() {
        let chars = Chars::ascii();
        let zones = sample_zones();
        let overlap = zones
            .as_ref()
            .and_then(|z| z.find(&chars, &text_of(" EST/EDT")).ok()?);
        assert_eq!(
            overlap,
            Some(Hit {
                start: 4,
                stop: 8,
                zone: 3,
            })
        );
        let popped = zones.as_ref().and_then(|z| {
            let (out, zone) = z.pop(&chars, &text_of("2019-09-28WIB19:17:34")).ok()?;
            let name = z.zone(zone?)?.name.clone();
            Some((string_of(&out), name))
        });
        assert_eq!(
            popped,
            Some(("2019-09-28 19:17:34".to_owned(), "WIB".to_owned()))
        );
        let prefix_word = zones
            .as_ref()
            .and_then(|z| z.find(&chars, &text_of("actualise")).ok());
        assert_eq!(prefix_word, Some(None));
        let underscore = zones
            .as_ref()
            .and_then(|z| z.find(&chars, &text_of("_WIB_")).ok());
        assert_eq!(underscore, Some(None));
    }
}
