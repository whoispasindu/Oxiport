//! The parts of links: labels, addresses and titles.

use std::ops::Range;

use crate::chars::is_link_space;
use crate::text::{after, byte_at, is_escape, part, run, unescape_char};
use crate::token::{Link, Title};
use crate::url::escape_url;

const LABEL_LENGTH: usize = 999;

/// The end of a label that starts at an index. `is_short` leaves no room for escaped characters beyond the limit.
pub fn label_end(src: &str, start: usize, is_short: bool) -> Option<usize> {
    let mut letters = after(src, start).char_indices();
    let (mut items, mut count) = (0, 0);
    let mut has_bracket = false;
    loop {
        let (index, letter) = letters.next()?;
        has_bracket |= letter == ']' && count <= LABEL_LENGTH;
        match letter {
            ']' if is_short && count > LABEL_LENGTH => return None,
            ']' => return has_bracket.then_some(start + index),
            '[' => return None,
            _ if items == LABEL_LENGTH => return None,
            '\\' => {
                let (_, escaped) = letters.next().filter(|&(_, letter)| letter != '\n')?;
                count += 1;
                has_bracket |= escaped == ']' && count <= LABEL_LENGTH;
            }
            _ => {}
        }
        items += 1;
        count += 1;
    }
}

fn skip_blanks(src: &str, start: usize) -> usize {
    start + run(src, start, |byte| matches!(byte, b' ' | b'\t'))
}

fn skip_spaces(src: &str, start: usize, end: usize) -> usize {
    (start + run(src, start, is_link_space)).min(end.max(start))
}

/// `helpers.parse_link_href`: the address and the index after it.
pub fn href(
    src: &str,
    start: usize,
    is_block: bool,
    max_level: usize,
) -> Option<(Range<usize>, usize)> {
    let mut pos = skip_blanks(src, start);
    if matches!(byte_at(src, pos), Some(b'\n' | b'\r')) {
        pos += if after(src, pos).starts_with("\r\n") {
            2
        } else {
            1
        };
        pos = skip_blanks(src, pos);
    }
    let first = byte_at(src, pos)?;
    if first == b'<' {
        return angle_href(src, pos + 1);
    }
    if is_block && is_link_space(first) {
        return None;
    }
    let start = pos;
    let mut level = 0;
    while let Some(byte) = byte_at(src, pos) {
        match byte {
            _ if is_link_space(byte) => break,
            ..32 | 0x7f => return None,
            b'\\' if is_escape(src, pos) => pos += 1,
            b'(' if level == max_level => return None,
            b'(' => level += 1,
            b')' if level == 0 => break,
            b')' => level -= 1,
            _ => {}
        }
        pos += 1;
    }
    (level == 0).then_some((start..pos, pos))
}

fn angle_href(src: &str, start: usize) -> Option<(Range<usize>, usize)> {
    let mut pos = start;
    loop {
        match byte_at(src, pos)? {
            b'>' => return Some((start..pos, pos + 1)),
            b'\\' if is_escape(src, pos) => pos += 1,
            b'<' | b'\n' | b'\r' | 0 => return None,
            _ => {}
        }
        pos += 1;
    }
}

/// `helpers.parse_link_title`.
pub fn title(src: &str, start: usize, end: usize) -> Option<(String, usize)> {
    if start >= end || !byte_at(src, start).is_some_and(is_link_space) {
        return None;
    }
    let opener = skip_spaces(src, start, end);
    if opener >= end {
        return None;
    }
    let closer = match byte_at(src, opener)? {
        b'(' => b')',
        quote @ (b'"' | b'\'') => quote,
        _ => return None,
    };
    let mut pos = opener + 1;
    while pos < end {
        match byte_at(src, pos)? {
            0 => return None,
            b'(' if closer == b')' => return None,
            b'\n' if is_blank_line(src, pos + 1, end) => return None,
            b'\\' if pos + 1 < end && is_escape(src, pos) => pos += 1,
            byte if byte == closer => {
                return Some((unescape_char(part(src, opener + 1..pos)), pos + 1));
            }
            _ => {}
        }
        pos += 1;
    }
    None
}

fn is_blank_line(src: &str, start: usize, end: usize) -> bool {
    let pos = skip_blanks(src, start);
    pos < end && byte_at(src, pos) == Some(b'\n')
}

/// `helpers.parse_link`: what comes after `(`.
pub fn link(src: &str, start: usize, max_level: usize) -> Option<(Link, usize)> {
    let (range, href_end) = href(src, start, false, max_level)?;
    let (text, end) = title(src, href_end, src.len()).unzip();
    let end = skip_spaces(src, end.unwrap_or(href_end), src.len());
    if byte_at(src, end) != Some(b')') {
        return None;
    }
    let link = Link {
        url: escape_url(&unescape_char(part(src, range))),
        title: match text {
            Some(text) if !text.is_empty() => Title::Some(text),
            _ => Title::Missing,
        },
        label: None,
    };
    Some((link, end + 1))
}
