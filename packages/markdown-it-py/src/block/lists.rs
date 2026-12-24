//! Bullet and ordered lists, with task list items.

use super::state::Parent;
use super::{Chain, State, interrupts, tokenize};
use crate::chars::{byte, cut, is_space, skip_spaces};
use crate::config::{Outcome, TASKLISTS};
use crate::token::{Attr, Meta, Token};

struct Marker {
    /// The position after the marker.
    after: usize,
    /// Where the number starts, for an ordered list.
    number: Option<usize>,
}

fn space_follows(state: &State<'_, '_>, pos: usize, max: usize) -> bool {
    pos >= max || is_space(byte(state.src, pos))
}

fn ordered_marker(state: &State<'_, '_>, line: usize) -> Option<Marker> {
    let info = state.line_info(line);
    let start = info.text_start();
    if start + 1 >= info.end || !byte(state.src, start).is_ascii_digit() {
        return None;
    }
    let mut pos = start + 1;
    loop {
        if pos >= info.end {
            return None;
        }
        let value = byte(state.src, pos);
        pos += 1;
        if value.is_ascii_digit() {
            if pos - start >= 10 {
                return None;
            }
            continue;
        }
        if matches!(value, b')' | b'.') {
            break;
        }
        return None;
    }
    space_follows(state, pos, info.end).then_some(Marker {
        after: pos,
        number: Some(start),
    })
}

fn bullet_marker(state: &State<'_, '_>, line: usize) -> Option<Marker> {
    let info = state.line_info(line);
    let start = info.text_start();
    if !matches!(byte(state.src, start), b'*' | b'-' | b'+') {
        return None;
    }
    space_follows(state, start + 1, info.end).then_some(Marker {
        after: start + 1,
        number: None,
    })
}

fn number_of<'s>(state: &State<'s, '_>, marker: &Marker) -> &'s str {
    marker
        .number
        .map_or("", |start| cut(state.src, start, marker.after - 1))
}

/// The marker of the list that starts at a line, if one may start there.
fn opening(state: &State<'_, '_>, start: usize, silent: bool) -> Option<Marker> {
    let info = state.line_info(start);
    if state.is_code_block(start)
        || (state.list_indent >= 0
            && info.indent - state.list_indent >= 4
            && info.indent < state.blk_indent)
    {
        return None;
    }
    let interrupting =
        silent && state.parent == Parent::Paragraph && info.indent >= state.blk_indent;
    let marker = match ordered_marker(state, start) {
        Some(marker) => {
            let value = number_of(state, &marker).parse::<i64>().unwrap_or(0);
            (!interrupting || value == 1).then_some(marker)?
        }
        None => bullet_marker(state, start)?,
    };
    let blank = skip_spaces(state.src, marker.after) >= info.end;
    (!(interrupting && blank)).then_some(marker)
}

/// `[ ]`, `[x]` or `[X]` before whitespace.
fn checkbox(state: &State<'_, '_>, pos: usize, max: usize) -> Option<bool> {
    if pos + 4 > max
        || byte(state.src, pos) != b'['
        || byte(state.src, pos + 2) != b']'
        || !is_space(byte(state.src, pos + 3))
    {
        return None;
    }
    match byte(state.src, pos + 1) {
        b' ' => Some(false),
        b'x' | b'X' => Some(true),
        _ => None,
    }
}

/// Puts the checkbox of a task on the item, if the item starts with a paragraph.
fn mark_task(state: &mut State<'_, '_>, item: usize, checked: bool) {
    let Some([open, inline]) = state.tokens.get_mut(item + 1..item + 3) else {
        return;
    };
    if open.kind != "paragraph_open" || inline.kind != "inline" {
        return;
    }
    let rest = inline.content.chars().skip(3).collect::<String>();
    inline.content = rest.trim_start_matches([' ', '\t', '\n', '\r']).to_owned();
    if let Some(token) = state.tokens.get_mut(item) {
        token.meta = Meta::Checked(checked);
    }
}

/// How far the content of the item is indented, and where it starts.
fn measure(state: &State<'_, '_>, line: usize, first: usize, after: usize) -> (i64, i64, usize) {
    let info = state.line_info(line);
    let initial = info.indent + (after as i64 - first as i64);
    let mut offset = initial;
    let mut pos = after;
    while pos < info.end {
        match byte(state.src, pos) {
            b'\t' => offset += 4 - (offset + info.offset).rem_euclid(4),
            b' ' => offset += 1,
            _ => break,
        }
        pos += 1;
    }
    let mut width = if pos >= info.end { 1 } else { offset - initial };
    if width > 4 {
        width = 1;
    }
    (initial + width, offset, pos)
}

struct List {
    end: usize,
    marker: char,
    tight: bool,
    after_empty: bool,
}

/// Parses one item and gives the line after it.
fn item(
    state: &mut State<'_, '_>,
    list: &mut List,
    start: usize,
    marker: &Marker,
) -> Outcome<usize> {
    let info = state.line_info(start);
    let (indent, offset, content) = measure(state, start, info.text_start(), marker.after);
    let at = state.tokens.len();
    let mut token = Token::new("list_item_open", "li", 1);
    token.markup = list.marker.to_string().into();
    token.info = number_of(state, marker).to_owned().into();
    state.push(token);
    let (tight, list_indent) = (state.tight, state.list_indent);
    state.list_indent = state.blk_indent;
    state.blk_indent = indent;
    state.tight = true;
    let mut changed = info;
    changed.shift = content - info.begin;
    changed.indent = offset;
    state.set_line(start, changed);
    let checked = if state.context.config.has(TASKLISTS) {
        checkbox(state, content, info.end)
    } else {
        None
    };
    if content >= info.end && state.is_empty(start + 1) {
        state.line = (state.line + 2).min(list.end);
    } else {
        tokenize(state, start, list.end)?;
    }
    if let Some(checked) = checked {
        mark_task(state, at, checked);
    }
    if !state.tight || list.after_empty {
        list.tight = false;
    }
    list.after_empty = state.line > start + 1 && state.is_empty(state.line - 1);
    state.blk_indent = state.list_indent;
    state.list_indent = list_indent;
    let mut restored = state.line_info(start);
    restored.shift = info.shift;
    restored.indent = info.indent;
    state.set_line(start, restored);
    state.tight = tight;
    let mut token = Token::new("list_item_close", "li", -1);
    token.markup = list.marker.to_string().into();
    state.push(token);
    let next = state.line;
    if let Some(token) = state.tokens.get_mut(at) {
        token.map = Some((start, next));
    }
    Ok(next)
}

/// The marker of the next item of the same list.
fn following(
    state: &mut State<'_, '_>,
    list: &List,
    next: usize,
    ordered: bool,
) -> Outcome<Option<Marker>> {
    if next >= list.end
        || state.line_info(next).indent < state.blk_indent
        || state.is_code_block(next)
        || interrupts(state, Chain::List, next, list.end)?
    {
        return Ok(None);
    }
    let marker = if ordered {
        ordered_marker(state, next)
    } else {
        bullet_marker(state, next)
    };
    Ok(marker.filter(|m| byte(state.src, m.after - 1) == list.marker as u8))
}

/// Adds the classes of task lists.
fn mark_classes(state: &mut State<'_, '_>, at: usize) {
    let level = state.tokens.get(at).map_or(0, |t| t.level);
    let mut found = false;
    for token in state.tokens.iter_mut().skip(at + 1) {
        if token.level == level + 1
            && token.kind == "list_item_open"
            && matches!(token.meta, Meta::Checked(_))
        {
            token.join_attr("class", "task-list-item");
            found = true;
        }
    }
    if found && let Some(token) = state.tokens.get_mut(at) {
        token.join_attr("class", "contains-task-list");
    }
}

fn hide_paragraphs(state: &mut State<'_, '_>, at: usize) {
    let level = state.level + 2;
    let mut i = at + 2;
    let length = state.tokens.len().saturating_sub(2);
    while i < length {
        let found = state
            .tokens
            .get(i)
            .is_some_and(|t| t.level == level && t.kind == "paragraph_open");
        if found {
            for hidden in [i, i + 2] {
                if let Some(token) = state.tokens.get_mut(hidden) {
                    token.hidden = true;
                }
            }
            i += 2;
        }
        i += 1;
    }
}

fn open_list(state: &mut State<'_, '_>, marker: &Marker, symbol: char) {
    let mut token = match marker.number {
        Some(_) => {
            let mut token = Token::new("ordered_list_open", "ol", 1);
            let value = number_of(state, marker).parse::<i64>().unwrap_or(0);
            if value != 1 {
                token.set_attr("start", Attr::Number(value));
            }
            token
        }
        None => Token::new("bullet_list_open", "ul", 1),
    };
    token.markup = symbol.to_string().into();
    state.push(token);
}

pub fn list(state: &mut State<'_, '_>, start: usize, end: usize, silent: bool) -> Outcome<bool> {
    let Some(mut marker) = opening(state, start, silent) else {
        return Ok(false);
    };
    if silent {
        return Ok(true);
    }
    let ordered = marker.number.is_some();
    let symbol = char::from(byte(state.src, marker.after - 1));
    let mut list = List {
        end,
        marker: symbol,
        tight: true,
        after_empty: false,
    };
    let at = state.tokens.len();
    open_list(state, &marker, symbol);
    let parent = state.parent;
    state.parent = Parent::List;
    let mut next = start;
    while next < end {
        state.context.watch.step()?;
        next = item(state, &mut list, next, &marker)?;
        match following(state, &list, next, ordered)? {
            Some(found) => marker = found,
            None => break,
        }
    }
    if state.context.config.has(TASKLISTS) {
        mark_classes(state, at);
    }
    let mut token = if ordered {
        Token::new("ordered_list_close", "ol", -1)
    } else {
        Token::new("bullet_list_close", "ul", -1)
    };
    token.markup = symbol.to_string().into();
    state.push(token);
    if let Some(token) = state.tokens.get_mut(at) {
        token.map = Some((start, next));
    }
    state.line = next;
    state.parent = parent;
    if list.tight {
        hide_paragraphs(state, at);
    }
    Ok(true)
}
