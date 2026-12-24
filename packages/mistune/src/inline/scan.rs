//! What the regular expressions for inline tokens match.

use std::ops::Range;

use super::InlineRule;
use crate::blocks::key_end;
use crate::chars::{is_decimal, is_link_space, is_space, is_word};
use crate::html_tag::{name_end, tag_end};
use crate::text::{after, before, byte_at, char_at, find, is_escape, part, run};

/// The end of what a rule matches at an index. The first character has been checked already.
pub fn rule_end(rule: InlineRule, src: &str, pos: usize) -> Option<usize> {
    let rest = after(src, pos);
    let opens = |marker: &str| {
        let letter = after(rest, 2).chars().next()?;
        let is_open = rest.starts_with(marker) && !is_space(letter) && !marker.contains(letter);
        is_open.then_some(pos + 2)
    };
    match rule {
        InlineRule::Escape => escapes(src, pos),
        InlineRule::CodeSpan => Some(pos + run(src, pos, |byte| byte == b'`')),
        InlineRule::Emphasis => Some(pos + run(src, pos, |byte| matches!(byte, b'*' | b'_'))),
        InlineRule::Link if rest.starts_with('[') => Some(pos + 1),
        InlineRule::Link => rest.starts_with("![").then_some(pos + 2),
        InlineRule::LinkClose => Some(pos + run(src, pos, |byte| byte == b']')),
        InlineRule::AutoLink => auto_link(src, pos),
        InlineRule::AutoEmail => auto_email(src, pos),
        InlineRule::InlineHtml => match rest.as_bytes() {
            [_, b'!' | b'?', ..] => Some(pos + 2),
            [_, b'/', letter, ..] if letter.is_ascii_alphabetic() => Some(pos + 3),
            [_, letter, ..] if letter.is_ascii_alphabetic() => Some(pos + 2),
            _ => None,
        },
        InlineRule::LineBreak => match run(src, pos, |byte| byte == b' ') {
            0 if rest.starts_with('\\') => break_end(src, pos + 1),
            0 | 1 => None,
            count => break_end(src, pos + count),
        },
        InlineRule::HardLineBreak | InlineRule::SoftBreak => {
            break_end(src, pos + run(src, pos, |byte| byte == b' '))
        }
        InlineRule::UrlLink => url_link(src, pos),
        InlineRule::Strikethrough => opens("~~"),
        InlineRule::Mark => opens("=="),
        InlineRule::Insert => opens("^^"),
        InlineRule::Superscript => script(src, pos, b'^'),
        InlineRule::Subscript => script(src, pos, b'~'),
        InlineRule::Footnote => {
            let start = rest.starts_with("[^").then_some(pos + 2)?;
            Some(key_end(src, start)? + 1)
        }
        InlineRule::InlineMath => math(src, pos).map(|(_, _, end)| end),
        InlineRule::Ruby => ruby(src, pos),
        InlineRule::InlineSpoiler => rest.starts_with(">!").then_some(pos + 2),
    }
}

fn escapes(src: &str, start: usize) -> Option<usize> {
    let mut pos = start;
    while is_escape(src, pos) {
        pos += 2;
    }
    (pos > start).then_some(pos)
}

/// The end of the white space from a line break on.
fn break_end(src: &str, pos: usize) -> Option<usize> {
    let rest = after(src, pos);
    let text = rest.trim_start_matches(is_space);
    rest.starts_with('\n')
        .then_some(pos + rest.len() - text.len())
}

fn auto_link(src: &str, pos: usize) -> Option<usize> {
    byte_at(src, pos + 1).filter(u8::is_ascii_alphabetic)?;
    let is_scheme = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'+' | b'-');
    let length = run(src, pos + 2, is_scheme);
    let colon = pos + 2 + length;
    if !(1..=31).contains(&length) || byte_at(src, colon) != Some(b':') {
        return None;
    }
    let end = colon + 1 + run(src, colon + 1, |byte| !matches!(byte, b'<' | b'>' | 0..=32));
    (byte_at(src, end) == Some(b'>')).then_some(end + 1)
}

fn auto_email(src: &str, pos: usize) -> Option<usize> {
    let is_name =
        |byte: u8| byte.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&byte);
    let length = run(src, pos + 1, is_name);
    let at = pos + 1 + length;
    if length == 0 || byte_at(src, at) != Some(b'@') {
        return None;
    }
    let is_host = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-');
    let end = at + 1 + run(src, at + 1, is_host);
    let is_valid = part(src, at + 1..end).split('.').all(|label| {
        (1..=63).contains(&label.len()) && !label.starts_with('-') && !label.ends_with('-')
    });
    (is_valid && byte_at(src, end) == Some(b'>')).then_some(end + 1)
}

/// `_INLINE_HTML_TAG`.
pub fn tag(src: &str, pos: usize) -> Option<usize> {
    if byte_at(src, pos + 1) != Some(b'/') {
        let end = name_end(src, pos + 1)?;
        return tag_end(after(src, end), false).map(|length| end + length);
    }
    let end = name_end(src, pos + 2)?;
    let rest = after(src, end).trim_start_matches(is_space);
    rest.starts_with('>').then_some(src.len() - rest.len() + 1)
}

/// The length of the start of a declaration, `_HTML_DECLARATION_START`.
pub fn declaration_length(text: &str) -> Option<usize> {
    let end = 2 + run(text, 2, |byte| byte.is_ascii_uppercase());
    (end > 2 && byte_at(text, end).is_some_and(is_link_space)).then_some(end + 1)
}

fn url_link(src: &str, pos: usize) -> Option<usize> {
    let rest = after(src, pos).strip_prefix("http")?;
    let rest = rest.strip_prefix('s').unwrap_or(rest).strip_prefix("://")?;
    let length = rest.find(|letter| letter == '<' || is_space(letter));
    let text = before(rest, length.unwrap_or(rest.len()));
    let is_mark = |letter| matches!(letter, '.' | ',' | ':' | ';' | '"' | '\'' | ')' | ']');
    let text = text.trim_end_matches(is_mark);
    let first = text.chars().next()?;
    (text.len() > first.len_utf8()).then_some(src.len() - rest.len() + text.len())
}

/// `SUPERSCRIPT_PATTERN` and `SUBSCRIPT_PATTERN`.
fn script(src: &str, pos: usize, marker: u8) -> Option<usize> {
    let start = pos + 1;
    let mut pos = start;
    let mut fallback = None;
    while let Some(letter) = char_at(src, pos) {
        if pos > start && byte_at(src, pos) == Some(marker) {
            return Some(pos + 1);
        }
        if letter != '\\' {
            if is_space(letter) {
                break;
            }
            pos += letter.len_utf8();
            continue;
        }
        let count = run(src, pos, |byte| byte == b'\\');
        let end = pos + count;
        match byte_at(src, end) {
            Some(byte) if byte == marker && count % 2 == 1 => {
                fallback = Some(end + 1);
                pos = end + 1;
            }
            Some(b' ') => pos = end + 1,
            _ => pos = end,
        }
    }
    fallback
}

/// `INLINE_MATH_PATTERN`: whether it is a block, the text and the end.
pub fn math(src: &str, pos: usize) -> Option<(bool, Range<usize>, usize)> {
    let start = pos + 1;
    if byte_at(src, start) == Some(b'$')
        && let Some(end) = math_end(src, start + 1, false)
        && byte_at(src, end + 1) == Some(b'$')
    {
        return Some((true, start + 1..end, end + 2));
    }
    if let Some((count, end)) = ticked_math(src, start) {
        return Some((false, start + count..end - count, end + 1));
    }
    if char_at(src, start).is_none_or(is_space) {
        return None;
    }
    let end = math_end(src, start, true).filter(|&end| end > start)?;
    let is_number = char_at(src, end + 1).is_some_and(is_decimal);
    (!is_number).then_some((false, start..end, end + 1))
}

/// The most backticks that are at a place and also before a later `$`, and the index of the first such `$`.
fn ticked_math(src: &str, start: usize) -> Option<(usize, usize)> {
    let ticks = run(src, start, |byte| byte == b'`');
    let mut best: Option<(usize, usize)> = None;
    let mut pos = start + 1;
    while best.map_or(0, |(count, _)| count) < ticks
        && let Some(end) = find(src, "$", pos)
    {
        let text = part(src, start..end);
        let count = text.len() - text.trim_end_matches('`').len();
        let count = count.min(text.len() / 2).min(ticks);
        if count > best.map_or(0, |(count, _)| count) {
            best = Some((count, end));
        }
        pos = end + 1;
    }
    best
}

/// The next `$` that is not escaped.
fn math_end(src: &str, start: usize, is_line: bool) -> Option<usize> {
    let mut pos = start;
    loop {
        match byte_at(src, pos)? {
            b'$' => return Some(pos),
            b'\n' if is_line => return None,
            b'\\' if matches!(byte_at(src, pos + 1), None | Some(b'\n')) => return None,
            b'\\' => pos += 2,
            _ => pos += 1,
        }
    }
}

/// `RUBY_PATTERN`.
pub fn ruby(src: &str, start: usize) -> Option<usize> {
    let word = |pos: usize, has_spaces: bool| {
        let rest = after(src, pos);
        let end = rest.find(|letter| !is_word(letter) && !(has_spaces && letter == ' '));
        end.filter(|&end| end > 0).map(|end| pos + end)
    };
    if byte_at(src, start) != Some(b'[') {
        return None;
    }
    let mut pos = start + 1;
    loop {
        let open = word(pos, false).filter(|&end| byte_at(src, end) == Some(b'('))?;
        let close = word(open + 1, true).filter(|&end| byte_at(src, end) == Some(b')'))?;
        pos = close + 1;
        if byte_at(src, pos) == Some(b']') {
            return Some(pos + 1);
        }
    }
}
