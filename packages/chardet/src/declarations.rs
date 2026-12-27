//! The places where documents name their encoding. All of them do what a regular expression of the original does.

pub mod coding;
pub mod ebcdic;

use std::borrow::Cow;
use std::collections::HashMap;

use crate::bytes::{find, is_at};

/// The encoding of a style sheet has to be within this many bytes.
const CSS_MAX: usize = 1024;

/// Whether a byte is a space for regular expressions.
fn is_space(byte: &u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}

fn is_quote(byte: &u8) -> bool {
    matches!(byte, b'"' | b'\'')
}

fn is_bracket(byte: &u8) -> bool {
    matches!(byte, b'<' | b'>')
}

/// Returns the first position from here on where the bytes are not like this.
fn skip(data: &[u8], start: usize, is_wanted: impl Fn(&u8) -> bool) -> usize {
    let rest = data.get(start..).unwrap_or_default();
    start + rest.iter().take_while(|byte| is_wanted(byte)).count()
}

/// Returns the position after an equals sign with spaces around it.
fn after_equals(data: &[u8], start: usize, is_space: impl Fn(&u8) -> bool) -> Option<usize> {
    let sign = skip(data, start, &is_space);
    (data.get(sign) == Some(&b'=')).then(|| skip(data, sign + 1, &is_space))
}

/// Returns a name without the spaces that Python's `str.strip` removes.
fn name(bytes: &[u8]) -> Option<&str> {
    let is_space = |character| matches!(character, ' ' | '\t'..='\r' | '\x1c'..='\x1f');
    let text = std::str::from_utf8(bytes).ok()?;
    text.is_ascii().then(|| text.trim_matches(is_space))
}

/// Stands for an HTML comment, so that the text around it stays apart.
const COMMENT: u8 = 0xFF;

/// Returns the bytes with one byte for every HTML comment. An unfinished one goes to the end.
pub fn without_comments(data: &[u8]) -> Cow<'_, [u8]> {
    let Some(mut start) = find(data, b"<!--", 0) else {
        return Cow::Borrowed(data);
    };
    let mut kept = data[..start].to_vec();
    while let Some(end) = find(data, b"-->", start + 2) {
        let position = end + 3;
        start = find(data, b"<!--", position).unwrap_or(data.len());
        kept.push(COMMENT);
        kept.extend_from_slice(&data[position..start]);
    }
    Cow::Owned(kept)
}

/// Returns the encoding that a style sheet begins with, which may be empty.
///
/// The original looks for `@charset "([^"]*)";`.
pub fn css(data: &[u8]) -> Option<&str> {
    let label = data[..data.len().min(CSS_MAX)].strip_prefix(b"@charset \"")?;
    let end = label.iter().position(|byte| *byte == b'"')?;
    label[end + 1..]
        .starts_with(b";")
        .then(|| name(&label[..end]))?
}

/// Returns the encoding in an XML declaration at the start, which may be empty.
///
/// The original looks for `(?:\xef\xbb\xbf)?[\s\xff]*<\?xml\s[^<>]*encoding\s*=\s*['"]([^'"]+)['"]`.
pub fn xml(data: &[u8]) -> Option<&str> {
    let text = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    let start = skip(text, 0, |byte| is_space(byte) || *byte == COMMENT);
    if !is_at(text, start, b"<?xml") || !text.get(start + 5).is_some_and(is_space) {
        return None;
    }
    let end = skip(text, start + 6, |byte| !is_bracket(byte));
    let value = (start + 6..end).rev().find_map(|at| {
        if !is_at(text, at, b"encoding") {
            return None;
        }
        let quote = after_equals(text, at + 8, is_space)?;
        text.get(quote).filter(|byte| is_quote(byte))?;
        let last = skip(text, quote + 1, |byte| !is_quote(byte));
        (last > quote + 1 && last < text.len()).then(|| &text[quote + 1..last])
    })?;
    name(value)
}

/// Returns the encodings in the `meta` tags of HTML.
pub fn html(data: &[u8]) -> impl Iterator<Item = &str> {
    let mut position = 0;
    std::iter::from_fn(move || {
        while let Some(start) = find(data, b"<", position) {
            position = start + 1;
            let Some((tag, attributes, end)) = tag(data, position) else {
                continue;
            };
            position = end;
            if tag.eq_ignore_ascii_case(b"meta")
                && data.get(end) == Some(&b'>')
                && let Some(found) = charset(attributes).and_then(name)
            {
                return Some(found);
            }
        }
        None
    })
}

/// Returns the name of the tag at a position, its attributes, and the position after them.
///
/// The original looks for `<(/?[a-z][^\s/<>=]*)((?:[^<>=]+|=\s*(?:"[^"]*"|'[^']*')?)*)(>?)`.
fn tag(data: &[u8], start: usize) -> Option<(&[u8], &[u8], usize)> {
    let letter = start + usize::from(data.get(start) == Some(&b'/'));
    data.get(letter).filter(|byte| byte.is_ascii_alphabetic())?;
    let is_name = |byte: &u8| !is_space(byte) && !matches!(byte, b'/' | b'<' | b'>' | b'=');
    let name_end = skip(data, letter, is_name);
    let mut end = name_end;
    loop {
        end = skip(data, end, |byte| !is_bracket(byte) && *byte != b'=');
        if data.get(end) != Some(&b'=') {
            return Some((&data[start..name_end], &data[name_end..end], end));
        }
        end = skip(data, end + 1, is_space);
        if data.get(end).is_some_and(is_quote)
            && let Some((_, after)) = quoted(data, end)
        {
            end = after;
        }
    }
}

/// Returns the encoding in the attributes of a `meta` tag.
fn charset(tag: &[u8]) -> Option<&[u8]> {
    let attributes = attributes(tag);
    let get = |name: &[u8]| attributes.get(name).copied();
    let is_blank = |value: &[u8]| value.iter().all(is_space);
    if let Some(value) = get(b"charset").filter(|value| !is_blank(value)) {
        return Some(value);
    }
    let kind = get(b"http-equiv").or_else(|| get(b"name"))?;
    let start = skip(kind, 0, is_space);
    let is_type = is_at(kind, start, b"content-type") && is_blank(&kind[start + 12..]);
    is_type.then(|| content_charset(get(b"content")?)).flatten()
}

/// Returns the first value of every attribute, by its name in lower case. It is empty if there is none.
///
/// The original looks for `([^\s=/>]+)(?:\s*=\s*(?:(["'])(.*?)\2|([^\s>"']+)))?`.
fn attributes(tag: &[u8]) -> HashMap<Vec<u8>, &[u8]> {
    let is_name = |byte: &u8| !is_space(byte) && !matches!(byte, b'=' | b'/' | b'>');
    let mut found = HashMap::new();
    let mut position = 0;
    loop {
        let start = skip(tag, position, |byte| !is_name(byte));
        if start == tag.len() {
            return found;
        }
        position = skip(tag, start, is_name);
        let name = tag[start..position].to_ascii_lowercase();
        let value = after_equals(tag, position, is_space).and_then(|at| quoted(tag, at));
        let (value, end) = value.unwrap_or((&[], position));
        position = end;
        found.entry(name).or_insert(value);
    }
}

/// Returns the value of an attribute, and the position after it.
fn quoted(tag: &[u8], start: usize) -> Option<(&[u8], usize)> {
    let quote = tag.get(start)?;
    if is_quote(quote) {
        let end = skip(tag, start + 1, |byte| byte != quote);
        return (end < tag.len()).then(|| (&tag[start + 1..end], end + 1));
    }
    let end = skip(tag, start, |byte| {
        !is_space(byte) && !is_quote(byte) && *byte != b'>'
    });
    (end > start).then(|| (&tag[start..end], end))
}

/// Returns the encoding in a content type.
///
/// The original looks for `charset[\t\n\f\r ]*=[\t\n\f\r ]*(?:(["'])([^"']+)\1|([^\s;"']+))`.
fn content_charset(content: &[u8]) -> Option<&[u8]> {
    let is_gap = |byte: &u8| is_space(byte) && *byte != b'\x0b';
    (0..content.len()).find_map(|at| {
        if !is_at(content, at, b"charset") {
            return None;
        }
        let start = after_equals(content, at + 7, is_gap)?;
        let quote = content.get(start)?;
        if is_quote(quote) {
            let end = skip(content, start + 1, |byte| !is_quote(byte));
            let is_closed = content.get(end) == Some(quote);
            return (is_closed && end > start + 1).then(|| &content[start + 1..end]);
        }
        let end = skip(content, start, |byte| {
            !is_space(byte) && !is_quote(byte) && *byte != b';'
        });
        (end > start).then(|| &content[start..end])
    })
}
