//! The rules that do not need other rules: text, newline, escape, backticks, autolink, HTML and entity.

use std::collections::HashMap;

use super::state::State;
use crate::chars::{
    byte, char_at, cut, entity as entity_value, is_escapable, is_letter_ignoring_case, is_space,
    is_valid_entity_code, skip_byte,
};
use crate::config::{HTML, Outcome};
use crate::html_tag::{special_end, tag_end, terminator};
use crate::token::Token;
use crate::url;

/// The characters that end a run of text.
fn is_terminator(value: u8) -> bool {
    matches!(
        value,
        b'\n'
            | b'!'
            | b'#'
            | b'$'
            | b'%'
            | b'&'
            | b'*'
            | b'+'
            | b'-'
            | b':'
            | b'<'
            | b'='
            | b'>'
            | b'@'
            | b'['
            | b'\\'
            | b']'
            | b'^'
            | b'_'
            | b'`'
            | b'{'
            | b'}'
            | b'~'
    )
}

pub fn text(state: &mut State<'_, '_>, silent: bool) -> bool {
    let rest = state.src.as_bytes().get(state.pos..).unwrap_or_default();
    let pos = rest
        .iter()
        .position(|&b| is_terminator(b))
        .map_or(state.pos_max, |found| state.pos + found);
    if pos == state.pos {
        return false;
    }
    if !silent {
        state.pending.push_str(cut(state.src, state.pos, pos));
    }
    state.pos = pos;
    true
}

pub fn newline(state: &mut State<'_, '_>, silent: bool) -> bool {
    let mut pos = state.pos;
    if byte(state.src, pos) != b'\n' {
        return false;
    }
    if !silent {
        let spaces = state.pending.len() - state.pending.trim_end_matches(' ').len();
        let (kind, keep) = match spaces {
            0 => ("softbreak", state.pending.len()),
            1 => ("softbreak", state.pending.len() - 1),
            _ => ("hardbreak", state.pending.len() - spaces),
        };
        state.pending.truncate(keep);
        state.push(Token::new(kind, "br", 0));
    }
    pos += 1;
    while pos < state.pos_max && is_space(byte(state.src, pos)) {
        pos += 1;
    }
    state.pos = pos;
    true
}

fn special(content: String, markup: String, info: &'static str) -> Token {
    let mut token = Token::new("text_special", "", 0);
    token.content = content;
    token.markup = markup.into();
    token.info = info.into();
    token
}

pub fn escape(state: &mut State<'_, '_>, silent: bool) -> bool {
    let mut pos = state.pos;
    if byte(state.src, pos) != b'\\' {
        return false;
    }
    pos += 1;
    if pos >= state.pos_max {
        return false;
    }
    let Some(found) = char_at(state.src, pos) else {
        return false;
    };
    if found == '\n' {
        if !silent {
            state.push(Token::new("hardbreak", "br", 0));
        }
        pos += 1;
        while pos < state.pos_max && is_space(byte(state.src, pos)) {
            pos += 1;
        }
    } else if found == ' ' {
        if !silent {
            state.push(special("\\".to_owned(), "\\".to_owned(), "escape"));
        }
    } else {
        if !silent {
            let original = format!("\\{found}");
            let escaped = found.is_ascii() && is_escapable(found as u8);
            let content = if escaped {
                found.to_string()
            } else {
                original.clone()
            };
            state.push(special(content, original, "escape"));
        }
        pos += found.len_utf8();
    }
    state.pos = pos;
    true
}

fn last_runs(src: &str) -> HashMap<usize, usize> {
    let mut runs = HashMap::new();
    let mut pos = 0;
    while let Some(found) = src.get(pos..).and_then(|rest| rest.find('`')) {
        let start = pos + found;
        pos = skip_byte(src, start, b'`');
        runs.insert(pos - start, start);
    }
    runs
}

/// The end of the run that closes a code span of `length` backticks, and where it starts.
fn closing_run(state: &State<'_, '_>, from: usize, length: usize) -> Option<(usize, usize)> {
    let mut end = from;
    while let Some(found) = state.src.get(end..).and_then(|rest| rest.find('`')) {
        let start = end + found;
        if start >= state.pos_max {
            return None;
        }
        end = skip_byte(state.src, start, b'`');
        if end > state.pos_max {
            return None;
        }
        if end - start == length {
            return Some((start, end));
        }
    }
    None
}

fn code_span(text: &str) -> String {
    let content = text.replace('\n', " ");
    let inner = content
        .strip_prefix(' ')
        .and_then(|rest| rest.strip_suffix(' '));
    match inner {
        Some(inner) if content.bytes().any(|b| b != b' ') => inner.to_owned(),
        _ => content,
    }
}

pub fn backticks(state: &mut State<'_, '_>, silent: bool) -> bool {
    let start = state.pos;
    if byte(state.src, start) != b'`' {
        return false;
    }
    let mut pos = start + 1;
    while pos < state.pos_max && byte(state.src, pos) == b'`' {
        pos += 1;
    }
    let length = pos - start;
    let src = state.src;
    let last = state.backticks.get_or_insert_with(|| last_runs(src));
    if last.get(&length).is_some_and(|&last| last >= pos)
        && let Some((close, end)) = closing_run(state, pos, length)
    {
        if !silent {
            let mut token = Token::new("code_inline", "code", 0);
            token.markup = cut(src, start, pos).to_owned().into();
            token.content = code_span(cut(src, pos, close));
            state.push(token);
        }
        state.pos = end;
        return true;
    }
    if !silent {
        state.pending.push_str(cut(src, start, pos));
    }
    state.pos = pos;
    true
}

fn is_scheme(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    (2..=32).contains(&scheme.len())
        && byte(scheme, 0).is_ascii_alphabetic()
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
        && !rest.bytes().any(|b| b <= 0x20 || matches!(b, b'<' | b'>'))
}

fn is_domain_label(label: &str) -> bool {
    (1..=63).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn is_email(url: &str) -> bool {
    let Some((name, domain)) = url.split_once('@') else {
        return false;
    };
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&b))
        && domain.split('.').all(is_domain_label)
}

fn autolink_token(kind: &'static str, nesting: i8) -> Token {
    let mut token = Token::new(kind, "a", nesting);
    token.markup = "autolink".into();
    token.info = "auto".into();
    token
}

pub fn autolink(state: &mut State<'_, '_>, silent: bool) -> Outcome<bool> {
    let start = state.pos;
    if byte(state.src, start) != b'<' {
        return Ok(false);
    }
    let inside = cut(state.src, start + 1, state.pos_max);
    let Some(end) = inside.find(['<', '>']) else {
        return Ok(false);
    };
    if byte(inside, end) == b'<' {
        return Ok(false);
    }
    let address = cut(inside, 0, end);
    let target = if is_scheme(address) {
        url::normalize(address)?
    } else if is_email(address) {
        url::normalize(&format!("mailto:{address}"))?
    } else {
        return Ok(false);
    };
    if !url::is_valid(&target) {
        return Ok(false);
    }
    if !silent {
        let text = url::normalize_text(address)?;
        let mut token = autolink_token("link_open", 1);
        token.set_attr("href", crate::token::Attr::Text(target));
        state.push(token);
        let mut token = Token::new("text", "", 0);
        token.content = text;
        state.push(token);
        state.push(autolink_token("link_close", -1));
    }
    state.pos += address.len() + 2;
    Ok(true)
}

pub fn html_inline(state: &mut State<'_, '_>, silent: bool) -> bool {
    let (src, pos) = (state.src, state.pos);
    if !state.context.config.has(HTML) || byte(src, pos) != b'<' || pos + 2 >= state.pos_max {
        return false;
    }
    let second = byte(src, pos + 1);
    if !(matches!(second, b'!' | b'?' | b'/') || second.is_ascii_alphabetic()) {
        return false;
    }
    let closer = terminator(src, pos);
    let last = *state
        .html_ends
        .entry(closer)
        .or_insert_with(|| src.rfind(closer));
    let short = src
        .get(pos..)
        .is_some_and(|r| r.starts_with("<!-->") || r.starts_with("<!--->"));
    if !short && last.is_none_or(|last| last < pos + 2) {
        return false;
    }
    let end = if matches!(second, b'!' | b'?') {
        special_end(src, pos, closer)
    } else {
        tag_end(src, pos)
    };
    let Some(end) = end else {
        return false;
    };
    if !silent {
        let mut token = Token::new("html_inline", "", 0);
        token.content = cut(src, pos, end).to_owned();
        state.push(token);
    }
    state.pos = end;
    true
}

/// `&#…;` at the start of a text: its length and the code point.
fn numeric_entity(rest: &str) -> Option<(usize, u32)> {
    let digits = rest.strip_prefix("&#")?;
    let (digits, radix, most, start) = match digits.strip_prefix(['x', 'X']) {
        Some(hex) => (hex, 16, 6, 3),
        None => (digits, 10, 7, 2),
    };
    let count = digits
        .bytes()
        .take_while(|b| char::from(*b).is_digit(radix))
        .count();
    if count == 0 || count > most || byte(digits, count) != b';' {
        return None;
    }
    let code = u32::from_str_radix(cut(digits, 0, count), radix).ok()?;
    Some((start + count + 1, code))
}

/// `&name;` at the start of a text: its length.
fn named_entity(rest: &str) -> Option<usize> {
    for (count, (at, c)) in rest.char_indices().skip(1).enumerate() {
        match c {
            ';' if count >= 2 => return Some(at + 1),
            _ if count >= 32 => return None,
            _ if is_letter_ignoring_case(c) || (count > 0 && c.is_ascii_digit()) => {}
            _ => return None,
        }
    }
    None
}

pub fn entity(state: &mut State<'_, '_>, silent: bool) -> Outcome<bool> {
    let pos = state.pos;
    if byte(state.src, pos) != b'&' || pos + 1 >= state.pos_max {
        return Ok(false);
    }
    let rest = cut(state.src, pos, state.src.len());
    let (length, content) = if byte(rest, 1) == b'#' {
        let Some((length, code)) = numeric_entity(rest) else {
            return Ok(false);
        };
        let valid = char::from_u32(code).filter(|_| is_valid_entity_code(code));
        (length, valid.unwrap_or('\u{fffd}').to_string())
    } else {
        let Some(length) = named_entity(rest) else {
            return Ok(false);
        };
        let Some(value) = entity_value(cut(rest, 1, length - 1))? else {
            return Ok(false);
        };
        (length, value)
    };
    if !silent {
        state.push(special(content, cut(rest, 0, length).to_owned(), "entity"));
    }
    state.pos += length;
    Ok(true)
}
