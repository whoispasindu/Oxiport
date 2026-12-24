//! Emphasis and strikethrough: their markers and what becomes of them.

use super::state::{Delimiter, State};
use crate::chars::{byte, char_at, char_before, cut, is_md_whitespace, is_punct, skip_byte};
use crate::config::{Outcome, SINGLE_TILDE};
use crate::token::Token;

struct Scanned {
    open: bool,
    close: bool,
    length: usize,
}

/// `scanDelims`
fn scan(state: &State<'_, '_>, marker: u8, split_word: bool) -> Outcome<Scanned> {
    let start = state.pos;
    let end = skip_byte(state.src, start, marker).min(state.pos_max);
    let before = char_before(state.src, start).unwrap_or(' ');
    let after = if end < state.pos_max {
        char_at(state.src, end).unwrap_or(' ')
    } else {
        ' '
    };
    let (last_punct, next_punct) = (is_punct(before)?, is_punct(after)?);
    let (last_space, next_space) = (is_md_whitespace(before), is_md_whitespace(after));
    let left = !(next_space || (next_punct && !(last_space || last_punct)));
    let right = !(last_space || (last_punct && !(next_space || next_punct)));
    Ok(Scanned {
        open: left && (split_word || !right || last_punct),
        close: right && (split_word || !left || next_punct),
        length: end.saturating_sub(start),
    })
}

fn text(content: String) -> Token {
    let mut token = Token::new("text", "", 0);
    token.content = content;
    token
}

/// Adds a text token for markers and remembers it as a delimiter.
fn mark(state: &mut State<'_, '_>, marker: u8, content: &str, length: usize, scanned: &Scanned) {
    state.push(text(content.to_owned()));
    let token = state.tokens.len() - 1;
    state.add_delimiter(Delimiter {
        marker,
        length: length as i64,
        token,
        end: None,
        open: scanned.open,
        close: scanned.close,
    });
}

pub fn emphasis(state: &mut State<'_, '_>, silent: bool) -> Outcome<bool> {
    let marker = byte(state.src, state.pos);
    if silent || !matches!(marker, b'_' | b'*') {
        return Ok(false);
    }
    let scanned = scan(state, marker, marker == b'*')?;
    let content = if marker == b'*' { "*" } else { "_" };
    for _ in 0..scanned.length {
        state.context.watch.step()?;
        mark(state, marker, content, scanned.length, &scanned);
    }
    state.pos += scanned.length;
    Ok(true)
}

pub fn strikethrough(state: &mut State<'_, '_>, silent: bool) -> Outcome<bool> {
    if silent || byte(state.src, state.pos) != b'~' {
        return Ok(false);
    }
    let scanned = scan(state, b'~', true)?;
    let mut length = scanned.length;
    let run = cut(state.src, state.pos, state.pos + length);
    if state.context.config.has(SINGLE_TILDE) {
        if length < 1 {
            return Ok(false);
        }
        if length > 2 {
            state.push(text(run.to_owned()));
        } else {
            mark(state, b'~', run, 0, &scanned);
        }
    } else {
        if length < 2 {
            return Ok(false);
        }
        if length % 2 == 1 {
            state.push(text("~".to_owned()));
            length -= 1;
        }
        for _ in 0..length / 2 {
            state.context.watch.step()?;
            mark(state, b'~', "~~", 0, &scanned);
        }
    }
    state.pos += scanned.length;
    Ok(true)
}

/// Turns a text token into one side of a pair.
fn become_tag(
    tokens: &mut [Token],
    at: usize,
    kind: &'static str,
    tag: &'static str,
    nesting: i8,
    markup: &str,
) {
    if let Some(token) = tokens.get_mut(at) {
        token.kind = kind;
        token.tag = tag;
        token.nesting = nesting;
        token.markup = markup.to_owned().into();
        token.content = String::new();
    }
}

fn content_of(tokens: &[Token], at: usize) -> &str {
    tokens.get(at).map_or("", |t| t.content.as_str())
}

fn strike_list(tokens: &mut [Token], list: &[Delimiter], single: bool, lone: &mut Vec<usize>) {
    for start in list {
        let Some(end) = start.end.and_then(|end| list.get(end)) else {
            continue;
        };
        if start.marker != b'~' {
            continue;
        }
        let markup = content_of(tokens, start.token).to_owned();
        if single && markup != content_of(tokens, end.token) {
            continue;
        }
        become_tag(tokens, start.token, "s_open", "s", 1, &markup);
        become_tag(tokens, end.token, "s_close", "s", -1, &markup);
        let before = end.token.checked_sub(1).and_then(|at| tokens.get(at));
        if before.is_some_and(|t| t.kind == "text" && t.content == "~") {
            lone.push(end.token - 1);
        }
    }
}

pub fn finish_strikethrough(state: &mut State<'_, '_>) {
    let single = state.context.config.has(SINGLE_TILDE);
    let tokens = &mut state.tokens;
    for at in std::iter::once(0).chain(state.tag_lists.iter().copied()) {
        let Some(list) = state.lists.get(at) else {
            continue;
        };
        let mut lone = Vec::new();
        strike_list(tokens, list, single, &mut lone);
        move_lone_markers(tokens, lone);
    }
}

/// A marker that was split off an odd run goes behind the closing tags that follow it.
fn move_lone_markers(tokens: &mut [Token], mut lone: Vec<usize>) {
    while let Some(from) = lone.pop() {
        let closing = tokens
            .get(from + 1..)
            .unwrap_or_default()
            .iter()
            .take_while(|t| t.kind == "s_close")
            .count();
        if closing > 0 && from + closing < tokens.len() {
            tokens.swap(from, from + closing);
        }
    }
}

fn emphasis_list(tokens: &mut [Token], list: &[Delimiter]) {
    let mut i = list.len();
    while i > 0 {
        i -= 1;
        let Some(start) = list.get(i).copied() else {
            continue;
        };
        if !matches!(start.marker, b'_' | b'*') {
            continue;
        }
        let Some(end_at) = start.end else {
            continue;
        };
        let Some(end) = list.get(end_at).copied() else {
            continue;
        };
        let strong = i > 0
            && list.get(i - 1).is_some_and(|outer| {
                outer.end == Some(end_at + 1)
                    && outer.marker == start.marker
                    && outer.token + 1 == start.token
            })
            && list
                .get(end_at + 1)
                .is_some_and(|d| d.token == end.token + 1);
        let (open, close, tag, markup) = match (strong, start.marker) {
            (true, b'*') => ("strong_open", "strong_close", "strong", "**"),
            (true, _) => ("strong_open", "strong_close", "strong", "__"),
            (false, b'*') => ("em_open", "em_close", "em", "*"),
            (false, _) => ("em_open", "em_close", "em", "_"),
        };
        become_tag(tokens, start.token, open, tag, 1, markup);
        become_tag(tokens, end.token, close, tag, -1, markup);
        if strong {
            let outer = [list.get(i - 1), list.get(end_at + 1)];
            for delimiter in outer.into_iter().flatten() {
                if let Some(token) = tokens.get_mut(delimiter.token) {
                    token.content = String::new();
                }
            }
            i -= 1;
        }
    }
}

pub fn finish_emphasis(state: &mut State<'_, '_>) {
    for at in std::iter::once(0).chain(state.tag_lists.iter().copied()) {
        if let Some(list) = state.lists.get(at) {
            emphasis_list(&mut state.tokens, list);
        }
    }
}
