//! Indented and fenced code.

use super::State;
use crate::chars::{byte, cut, skip_byte, skip_spaces};
use crate::config::Outcome;
use crate::token::Token;

pub fn code(state: &mut State<'_, '_>, start: usize, end: usize) -> Outcome<bool> {
    if !state.is_code_block(start) {
        return Ok(false);
    }
    let mut next = start + 1;
    let mut last = next;
    while next < end {
        if state.is_empty(next) {
            next += 1;
        } else if state.is_code_block(next) {
            next += 1;
            last = next;
        } else {
            break;
        }
    }
    state.line = last;
    let mut token = Token::new("code_block", "code", 0);
    token.content = state.get_lines(start, last, 4 + state.blk_indent, false) + "\n";
    token.map = Some((start, last));
    state.push(token);
    Ok(true)
}

/// Whether a line closes a fence of `length` markers.
fn closes(state: &State<'_, '_>, line: usize, marker: u8, length: usize) -> bool {
    let info = state.line_info(line);
    let start = info.text_start();
    if start >= info.end || byte(state.src, start) != marker || state.is_code_block(line) {
        return false;
    }
    let after = skip_byte(state.src, start, marker);
    after - start >= length && skip_spaces(state.src, after) >= info.end
}

/// The line that ends the content, and whether it closes the fence.
fn find_end(
    state: &State<'_, '_>,
    start: usize,
    end: usize,
    marker: u8,
    length: usize,
) -> (usize, bool) {
    let mut next = start + 1;
    while next < end {
        let info = state.line_info(next);
        if info.text_start() < info.end && info.indent < state.blk_indent {
            break;
        }
        if closes(state, next, marker, length) {
            return (next, true);
        }
        next += 1;
    }
    (next, false)
}

pub fn fence(state: &mut State<'_, '_>, start: usize, end: usize, silent: bool) -> Outcome<bool> {
    let info = state.line_info(start);
    let first = info.text_start();
    if state.is_code_block(start) || first + 3 > info.end {
        return Ok(false);
    }
    let marker = byte(state.src, first);
    if marker != b'~' && marker != b'`' {
        return Ok(false);
    }
    let after = skip_byte(state.src, first, marker);
    let length = after - first;
    let params = cut(state.src, after, info.end);
    if length < 3 || (marker == b'`' && params.contains('`')) {
        return Ok(false);
    }
    if silent {
        return Ok(true);
    }
    let (next, closed) = find_end(state, start, end, marker, length);
    state.context.watch.step()?;
    state.line = next + usize::from(closed);
    let mut token = Token::new("fence", "code", 0);
    token.info = params.to_owned().into();
    token.content = state.get_lines(start + 1, next, info.indent, true);
    token.markup = cut(state.src, first, after).to_owned().into();
    token.map = Some((start, state.line));
    state.push(token);
    Ok(true)
}
