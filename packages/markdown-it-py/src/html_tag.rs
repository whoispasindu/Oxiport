//! The regular expressions for HTML, written out. All of them are greedy without a way back.

use crate::chars::{byte, cut};

fn is_ws(value: u8) -> bool {
    matches!(value, b' ' | b'\t' | b'\n' | b'\r')
}

fn skip_ws(text: &str, mut pos: usize) -> usize {
    while is_ws(byte(text, pos)) {
        pos += 1;
    }
    pos
}

fn skip_while(text: &str, mut pos: usize, wanted: impl Fn(u8) -> bool) -> usize {
    while text.as_bytes().get(pos).is_some_and(|b| wanted(*b)) {
        pos += 1;
    }
    pos
}

fn tag_name(text: &str, pos: usize) -> Option<usize> {
    byte(text, pos)
        .is_ascii_alphabetic()
        .then(|| skip_while(text, pos + 1, |b| b.is_ascii_alphanumeric() || b == b'-'))
}

fn value_end(text: &str, pos: usize) -> Option<usize> {
    match byte(text, pos) {
        quote @ (b'"' | b'\'') => cut(text, pos + 1, text.len())
            .find(char::from(quote))
            .map(|found| pos + found + 2),
        _ => {
            let end = skip_while(text, pos, |b| {
                b > 0x20 && !matches!(b, b'"' | b'\'' | b'=' | b'<' | b'>' | b'`')
            });
            (end > pos).then_some(end)
        }
    }
}

/// The end of one attribute that starts with whitespace at `pos`.
fn attribute_end(text: &str, pos: usize) -> Option<usize> {
    let name = skip_ws(text, pos);
    let first = byte(text, name);
    if name == pos || !(first.is_ascii_alphabetic() || matches!(first, b'_' | b':')) {
        return None;
    }
    let end = skip_while(text, name + 1, |b| {
        b.is_ascii_alphanumeric() || matches!(b, b':' | b'.' | b'_' | b'-')
    });
    let equals = skip_ws(text, end);
    if byte(text, equals) != b'=' {
        return Some(end);
    }
    Some(value_end(text, skip_ws(text, equals + 1)).unwrap_or(end))
}

fn open_tag(text: &str, pos: usize) -> Option<usize> {
    let mut end = tag_name(text, pos + 1)?;
    while let Some(next) = attribute_end(text, end) {
        end = next;
    }
    end = skip_ws(text, end);
    end += usize::from(byte(text, end) == b'/');
    (byte(text, end) == b'>').then_some(end + 1)
}

fn close_tag(text: &str, pos: usize) -> Option<usize> {
    if byte(text, pos + 1) != b'/' {
        return None;
    }
    let end = skip_ws(text, tag_name(text, pos + 2)?);
    (byte(text, end) == b'>').then_some(end + 1)
}

/// The end of an opening or closing tag at `pos`.
pub fn tag_end(text: &str, pos: usize) -> Option<usize> {
    if byte(text, pos) != b'<' {
        return None;
    }
    open_tag(text, pos).or_else(|| close_tag(text, pos))
}

/// The end of a comment, processing instruction, declaration or CDATA section at `pos`.
pub fn special_end(text: &str, pos: usize, terminator: &str) -> Option<usize> {
    let rest = cut(text, pos, text.len());
    let from = match (byte(rest, 1), byte(rest, 2)) {
        (b'?', _) => 2,
        (b'!', b'-') => {
            if rest.starts_with("<!-->") {
                return Some(pos + 5);
            }
            if rest.starts_with("<!--->") {
                return Some(pos + 6);
            }
            if !rest.starts_with("<!--") {
                return None;
            }
            4
        }
        (b'!', b'[') if rest.starts_with("<![CDATA[") => 9,
        (b'!', letter) if letter.is_ascii_alphabetic() => 3,
        _ => return None,
    };
    let found = rest.get(from..)?.find(terminator)?;
    Some(pos + from + found + terminator.len())
}

/// What closes the construct that starts at `pos`.
pub fn terminator(text: &str, pos: usize) -> &'static str {
    let rest = cut(text, pos, text.len());
    match byte(rest, 1) {
        b'?' => "?>",
        b'!' if rest.starts_with("<!--") => "-->",
        b'!' if rest.starts_with("<![CDATA[") => "]]>",
        _ => ">",
    }
}
