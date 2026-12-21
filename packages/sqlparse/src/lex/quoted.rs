//! Strings, quoted names, block comments and dollar-quoted literals.

use std::collections::HashMap;

use super::source::Source;
use crate::chars::{is_letter, is_word};
use crate::kind::Kind;

/// The end of a string in `'` or `"`. A doubled quote or a backslash keeps it open, unless no other end is found.
pub fn string(source: Source<'_>, start: usize, quote: u8) -> Option<usize> {
    let mut pos = start + 1;
    let mut fallback = None;
    while let Some(byte) = source.byte(pos) {
        let doubled = source.byte(pos + 1) == Some(quote);
        if byte == quote && !doubled {
            return Some(pos + 1);
        }
        if byte == quote || byte == b'\\' && doubled {
            fallback = Some(pos + 1 + usize::from(byte == b'\\'));
            pos += 1;
        }
        pos += 1;
    }
    fallback
}

/// The end of a name in `` ` `` or `´`. A doubled tick keeps it open, unless no other end is found.
pub fn ticks(source: Source<'_>, start: usize, tick: &str) -> Option<usize> {
    let mut pos = start + tick.len();
    let mut fallback = None;
    while let Some(length) = source.rest(pos).find(tick) {
        let end = pos + length + tick.len();
        if !source.starts(end, tick) {
            return Some(end);
        }
        fallback = Some(end);
        pos = end + tick.len();
    }
    fallback
}

/// The end of a name in square brackets.
pub fn brackets(source: Source<'_>, start: usize) -> Option<usize> {
    if source
        .before(start)
        .is_some_and(|ch| is_word(ch) || matches!(ch, ']' | ')'))
    {
        return None;
    }
    let end = source.rest(start + 1).find(['[', ']'])? + start + 1;
    (end > start + 1 && source.byte(end) == Some(b']')).then_some(end + 1)
}

/// Finds the ends of block comments and dollar-quoted literals in linear time overall.
#[derive(Default)]
pub struct Spans<'a> {
    unclosed_comment: bool,
    dollars: Option<HashMap<&'a str, Vec<usize>>>,
}

impl<'a> Spans<'a> {
    /// The block comment that opens here.
    pub fn comment(&mut self, source: Source<'a>, start: usize) -> Option<(usize, Kind)> {
        if self.unclosed_comment || !source.starts(start, "/*") {
            return None;
        }
        let hint = source.byte(start + 2) == Some(b'+');
        let open = start + 2 + usize::from(hint);
        let length = source.rest(open).find("*/");
        self.unclosed_comment = length.is_none();
        let kind = if hint {
            Kind::BlockHint
        } else {
            Kind::BlockComment
        };
        Some((open + length? + 2, kind))
    }

    /// The dollar-quoted literal that opens here.
    pub fn dollar(&mut self, source: Source<'a>, start: usize) -> Option<usize> {
        if source
            .before(start)
            .is_some_and(|ch| is_word(ch) || matches!(ch, '"' | '$'))
        {
            return None;
        }
        let tag = tag(source, start)?;
        let places = self
            .dollars
            .get_or_insert_with(|| all_tags(source))
            .get(tag)?;
        let index = places.partition_point(|&place| place < start + tag.len());
        places.get(index).map(|place| place + tag.len())
    }
}

fn tag(source: Source<'_>, start: usize) -> Option<&str> {
    let first = source.at(start + 1)?;
    let end = if first == '_' || is_letter(first) {
        source.run(source.after(start + 1), is_word)
    } else {
        start + 1
    };
    (source.byte(end) == Some(b'$')).then(|| source.slice(start, end + 1))
}

fn all_tags(source: Source<'_>) -> HashMap<&str, Vec<usize>> {
    let mut places: HashMap<&str, Vec<usize>> = HashMap::new();
    for (start, _) in source.0.match_indices('$') {
        if let Some(tag) = tag(source, start) {
            places.entry(tag).or_default().push(start);
        }
    }
    places
}
