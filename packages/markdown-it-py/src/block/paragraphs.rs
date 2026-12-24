//! Paragraphs and underlined headings.

use super::state::Parent;
use super::{Chain, State, interrupts};
use crate::chars::{ascii_trim, byte, skip_byte, skip_spaces};
use crate::config::Outcome;
use crate::token::Token;

fn inline_token(content: String, map: (usize, usize)) -> Token {
    let mut token = Token::new("inline", "", 0);
    token.content = content;
    token.map = Some(map);
    token.children = Some(Vec::new());
    token
}

/// The marker of an underline at a line.
fn underline(state: &State<'_, '_>, line: usize) -> Option<u8> {
    let info = state.line_info(line);
    let start = info.text_start();
    if info.indent < state.blk_indent || start >= info.end {
        return None;
    }
    let marker = byte(state.src, start);
    if !matches!(marker, b'-' | b'=') {
        return None;
    }
    let after = skip_spaces(state.src, skip_byte(state.src, start, marker));
    (after >= info.end).then_some(marker)
}

pub fn lheading(state: &mut State<'_, '_>, start: usize, end: usize) -> Outcome<bool> {
    let mut next = start + 1;
    if state.is_code_block(start) {
        return Ok(false);
    }
    let before = state.parent;
    state.parent = Parent::Paragraph;
    let mut found = None;
    while next < end && !state.is_empty(next) {
        state.context.watch.step()?;
        let indent = state.line_info(next).indent;
        if indent - state.blk_indent <= 3 {
            found = underline(state, next);
            if found.is_some() {
                break;
            }
            if indent >= 0 && interrupts(state, Chain::Paragraph, next, end)? {
                break;
            }
        }
        next += 1;
    }
    let Some(marker) = found else {
        return Ok(false);
    };
    let content = state.get_lines(start, next, state.blk_indent, false);
    let content = ascii_trim(&content).to_owned();
    state.line = next + 1;
    let (tag, markup) = if marker == b'=' {
        ("h1", "=")
    } else {
        ("h2", "-")
    };
    let mut token = Token::new("heading_open", tag, 1);
    token.markup = markup.into();
    token.map = Some((start, next + 1));
    state.push(token);
    state.push(inline_token(content, (start, next)));
    let mut token = Token::new("heading_close", tag, -1);
    token.markup = markup.into();
    state.push(token);
    state.parent = before;
    Ok(true)
}

pub fn paragraph(state: &mut State<'_, '_>, start: usize) -> Outcome<bool> {
    let mut next = start + 1;
    let end = state.line_max;
    let before = state.parent;
    state.parent = Parent::Paragraph;
    while next < end {
        state.context.watch.step()?;
        if state.is_empty(next) {
            break;
        }
        let indent = state.line_info(next).indent;
        if indent - state.blk_indent <= 3
            && indent >= 0
            && interrupts(state, Chain::Paragraph, next, end)?
        {
            break;
        }
        next += 1;
    }
    let content = state.get_lines(start, next, state.blk_indent, false);
    let content = ascii_trim(&content).to_owned();
    state.line = next;
    let mut token = Token::new("paragraph_open", "p", 1);
    token.map = Some((start, next));
    state.push(token);
    state.push(inline_token(content, (start, next)));
    state.push(Token::new("paragraph_close", "p", -1));
    state.parent = before;
    Ok(true)
}
