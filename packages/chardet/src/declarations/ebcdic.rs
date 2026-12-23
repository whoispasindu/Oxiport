//! Encodings that are declared in EBCDIC.

use super::skip;
use crate::bytes::is_at;
use crate::tables::Id;

/// The character `<` in EBCDIC.
pub const LESS_THAN: u8 = 0x4C;

/// This differs from the `cp037` of the original in one character: the euro sign instead of a currency sign.
const CP1140: Id = Id::named("cp1140");
const CURRENCY: u8 = 0xA4;

/// EBCDIC text has at least a quarter of bytes that are not ASCII.
const MIN_HIGH: f64 = 0.25;

/// Returns the declared encodings, and whether they are in XML.
///
/// The original looks for `<(?:meta|\?xml)[^<>]*`, and in it for
/// `(?:charset|encoding)\s*=\s*(?:[^\sA-Za-z0-9._-]\s*)?([A-Za-z][A-Za-z0-9._-]+)`.
pub fn declarations(data: &[u8]) -> impl Iterator<Item = (String, bool)> {
    let high = data.iter().filter(|byte| !byte.is_ascii()).count();
    let is_likely = high as f64 >= data.len() as f64 * MIN_HIGH && has_tag(data);
    let text: Vec<u8> = if is_likely {
        data.iter().map(|byte| to_latin(*byte)).collect()
    } else {
        Vec::new()
    };
    let mut position = 0;
    let mut end = 0;
    let mut is_xml = false;
    std::iter::from_fn(move || {
        while position < text.len() {
            let at = position;
            position += 1;
            if at >= end {
                is_xml = is_at(&text, at, b"<?xml");
                if is_xml || is_at(&text, at, b"<meta") {
                    position = at + 5;
                    end = skip(&text, position, |byte| !matches!(byte, b'<' | b'>'));
                }
            } else if let Some((from, to)) = value(&text[..end], at) {
                position = to;
                let name = text[from..to].iter().map(|byte| char::from(*byte));
                return Some((name.collect(), is_xml));
            }
        }
        None
    })
}

fn to_latin(byte: u8) -> u8 {
    let character = CP1140.character(byte).0;
    character
        .and_then(|it| u8::try_from(it).ok())
        .unwrap_or(CURRENCY)
}

/// Whether the first characters of a tag are somewhere, which is cheaper to find than the tag.
fn has_tag(data: &[u8]) -> bool {
    data.windows(2)
        .any(|pair| pair[0] == LESS_THAN && matches!(to_latin(pair[1]), b'm' | b'M' | b'?'))
}

fn is_space(byte: &u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | 0x1C..=0x20 | 0x85 | 0xA0)
}

fn is_name(byte: &u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
}

/// Returns where the name of the encoding is that is declared at a position.
fn value(text: &[u8], at: usize) -> Option<(usize, usize)> {
    let length = [&b"charset"[..], b"encoding"]
        .iter()
        .find(|word| is_at(text, at, word))?
        .len();
    let mut start = super::after_equals(text, at + length, is_space)?;
    if text.get(start).is_some_and(|byte| !is_name(byte)) {
        start = skip(text, start + 1, is_space);
    }
    text.get(start).filter(|byte| byte.is_ascii_alphabetic())?;
    let end = skip(text, start, is_name);
    (end > start + 1).then_some((start, end))
}
