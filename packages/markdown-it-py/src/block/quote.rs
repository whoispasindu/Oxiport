//! Block quotes and alerts.

use super::state::{Line, Parent};
use super::{Chain, State, interrupts, tokenize};
use crate::chars::{byte, cut, is_space};
use crate::config::{ALERTS, Outcome};
use crate::token::{Attr, Meta, Token};

/// Moves a line that starts with `>` past the marker, and says whether nothing follows.
fn strip_marker(state: &mut State<'_, '_>, line: usize, mut pos: usize, max: usize) -> bool {
    let mut info = state.line_info(line);
    let mut initial = info.indent + 1;
    let mut offset = initial;
    let mut adjust = 0;
    let mut spaced = true;
    match byte(state.src, pos) {
        b' ' => {
            pos += 1;
            initial += 1;
            offset += 1;
        }
        b'\t' if (info.offset + offset).rem_euclid(4) == 3 => {
            pos += 1;
            initial += 1;
            offset += 1;
        }
        b'\t' => adjust = 1,
        _ => spaced = false,
    }
    info.begin = pos;
    while pos < max && is_space(byte(state.src, pos)) {
        offset += if byte(state.src, pos) == b'\t' {
            4 - (offset + info.offset + adjust).rem_euclid(4)
        } else {
            1
        };
        pos += 1;
    }
    info.offset = info.indent + 1 + i64::from(spaced);
    info.indent = offset - initial;
    info.shift = pos - info.begin;
    state.set_line(line, info);
    pos >= max
}

/// Takes lines into the quote until it ends, and keeps how they were.
fn collect(
    state: &mut State<'_, '_>,
    start: usize,
    end: usize,
    mut last_empty: bool,
    old: &mut Vec<Line>,
) -> Outcome<usize> {
    let mut next = start + 1;
    while next < end {
        state.context.watch.step()?;
        let info = state.line_info(next);
        let pos = info.text_start();
        if pos >= info.end {
            break;
        }
        if byte(state.src, pos) == b'>' && info.indent >= state.blk_indent {
            old.push(info);
            last_empty = strip_marker(state, next, pos + 1, info.end);
            next += 1;
            continue;
        }
        if last_empty {
            break;
        }
        if interrupts(state, Chain::Quote, next, end)? {
            state.line_max = next;
            if state.blk_indent != 0 {
                let mut info = state.line_info(next);
                old.push(info);
                info.indent -= state.blk_indent;
                state.set_line(next, info);
            }
            break;
        }
        let mut info = state.line_info(next);
        old.push(info);
        info.indent = -1;
        state.set_line(next, info);
        next += 1;
    }
    Ok(next)
}

const ALERT_KINDS: [(&str, &str, &str); 5] = [
    ("NOTE", "Note", "markdown-alert markdown-alert-note"),
    ("TIP", "Tip", "markdown-alert markdown-alert-tip"),
    (
        "IMPORTANT",
        "Important",
        "markdown-alert markdown-alert-important",
    ),
    (
        "WARNING",
        "Warning",
        "markdown-alert markdown-alert-warning",
    ),
    (
        "CAUTION",
        "Caution",
        "markdown-alert markdown-alert-caution",
    ),
];

/// `[!KIND]` on the first line of a quote.
fn alert_kind(
    state: &State<'_, '_>,
    start: usize,
) -> Option<(&'static str, &'static str, &'static str)> {
    let info = state.line_info(start);
    let line = cut(state.src, info.text_start(), info.end);
    let line = line.trim_end_matches([' ', '\t']);
    let name = line.strip_prefix("[!")?.strip_suffix(']')?;
    let upper: String = name
        .chars()
        .map(|c| match c {
            '\u{131}' => 'I',
            '\u{17f}' => 'S',
            _ => c.to_ascii_uppercase(),
        })
        .collect();
    ALERT_KINDS.into_iter().find(|kind| kind.0 == upper)
}

fn marked(kind: &'static str, tag: &'static str, nesting: i8) -> Token {
    let mut token = Token::new(kind, tag, nesting);
    token.markup = ">".into();
    token
}

/// The tokens around the content, and the content.
fn content(state: &mut State<'_, '_>, start: usize, next: usize) -> Outcome<usize> {
    let kind = if state.context.config.has(ALERTS) && next > start {
        alert_kind(state, start)
    } else {
        None
    };
    let at = state.tokens.len();
    let Some((upper, title, class)) = kind else {
        state.push(marked("blockquote_open", "blockquote", 1));
        tokenize(state, start, next)?;
        state.push(marked("blockquote_close", "blockquote", -1));
        return Ok(at);
    };
    let mut token = marked("alert_open", "div", 1);
    token.set_attr("class", Attr::Text(class.to_owned()));
    token.info = upper.into();
    token.meta = Meta::Kind(upper);
    state.push(token);
    let mut token = Token::new("alert_title_open", "p", 1);
    token.set_attr("class", Attr::Text("markdown-alert-title".to_owned()));
    state.push(token);
    let mut token = Token::new("inline", "", 0);
    token.content = title.to_owned();
    token.children = Some(Vec::new());
    state.push(token);
    state.push(Token::new("alert_title_close", "p", -1));
    if start + 1 < next {
        tokenize(state, start + 1, next)?;
    } else {
        state.line = next;
    }
    state.push(marked("alert_close", "div", -1));
    Ok(at)
}

pub fn blockquote(
    state: &mut State<'_, '_>,
    start: usize,
    end: usize,
    silent: bool,
) -> Outcome<bool> {
    let line_max = state.line_max;
    let info = state.line_info(start);
    let pos = info.text_start();
    if state.is_code_block(start) || byte(state.src, pos) != b'>' {
        return Ok(false);
    }
    if silent {
        return Ok(true);
    }
    let mut old = vec![info];
    let last_empty = strip_marker(state, start, pos + 1, info.end);
    let parent = state.parent;
    state.parent = Parent::Blockquote;
    let next = collect(state, start, end, last_empty, &mut old)?;
    let indent = state.blk_indent;
    state.blk_indent = 0;
    let open = content(state, start, next)?;
    state.line_max = line_max;
    state.parent = parent;
    let line = state.line;
    if let Some(token) = state.tokens.get_mut(open) {
        token.map = Some((start, line));
    }
    for (at, info) in old.into_iter().enumerate() {
        state.set_line(start + at, info);
    }
    state.blk_indent = indent;
    Ok(true)
}
