//! GFM tables.

use super::state::Parent;
use super::{Chain, State, interrupts};
use crate::chars::{byte, cut, is_space, md_trim};
use crate::config::Outcome;
use crate::token::{Attr, Token};

/// The most empty cells that are filled in.
const MAX_AUTOCOMPLETED_CELLS: i64 = 0x10000;

fn is_rule_char(value: u8) -> bool {
    matches!(value, b'|' | b'-' | b':')
}

fn line_text<'s>(state: &State<'s, '_>, line: usize) -> &'s str {
    let info = state.line_info(line);
    cut(state.src, info.text_start(), info.end)
}

/// Splits a row at the pipes that no backslash is before.
fn split_row(row: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut done = 0;
    for (at, _) in row.match_indices('|') {
        if at > 0 && byte(row, at - 1) == b'\\' {
            current.push_str(cut(row, done, at - 1));
            done = at;
        } else {
            current.push_str(cut(row, done, at));
            cells.push(std::mem::take(&mut current));
            done = at + 1;
        }
    }
    current.push_str(cut(row, done, row.len()));
    cells.push(current);
    cells
}

fn cells_of(row: &str) -> Vec<String> {
    let mut cells = split_row(row);
    if cells.last().is_some_and(String::is_empty) {
        cells.pop();
    }
    if cells.first().is_some_and(String::is_empty) {
        cells.remove(0);
    }
    cells
}

/// The alignments that the line under the head asks for.
fn alignments(line: &str) -> Option<Vec<&'static str>> {
    let columns: Vec<&str> = line.split('|').collect();
    let mut aligns = Vec::new();
    for (i, column) in columns.iter().enumerate() {
        let text = md_trim(column);
        if text.is_empty() {
            if i == 0 || i == columns.len() - 1 {
                continue;
            }
            return None;
        }
        let dashes = text.strip_prefix(':').unwrap_or(text);
        let dashes = dashes.strip_suffix(':').unwrap_or(dashes);
        if dashes.is_empty() || !dashes.bytes().all(|b| b == b'-') {
            return None;
        }
        aligns.push(match (text.starts_with(':'), text.ends_with(':')) {
            (true, true) => "center",
            (false, true) => "right",
            (true, false) => "left",
            (false, false) => "",
        });
    }
    Some(aligns)
}

/// Whether the second line can be the line under the head.
fn is_delimiter_line(state: &State<'_, '_>, line: usize) -> bool {
    let info = state.line_info(line);
    let pos = info.text_start();
    if pos + 1 >= info.end {
        return false;
    }
    let (first, second) = (byte(state.src, pos), byte(state.src, pos + 1));
    if !is_rule_char(first) || !(is_rule_char(second) || is_space(second)) {
        return false;
    }
    if first == b'-' && is_space(second) {
        return false;
    }
    cut(state.src, pos + 2, info.end)
        .bytes()
        .all(|b| is_rule_char(b) || is_space(b))
}

struct Header {
    columns: Vec<String>,
    aligns: Vec<&'static str>,
}

fn header(state: &State<'_, '_>, start: usize, end: usize) -> Option<Header> {
    let next = start + 1;
    if start + 2 > end
        || state.line_info(next).indent < state.blk_indent
        || state.is_code_block(next)
        || !is_delimiter_line(state, next)
    {
        return None;
    }
    let aligns = alignments(line_text(state, next))?;
    let line = md_trim(line_text(state, start));
    if !line.contains('|') || state.is_code_block(start) {
        return None;
    }
    let columns = cells_of(line);
    (!columns.is_empty() && columns.len() == aligns.len()).then_some(Header { columns, aligns })
}

fn mapped(kind: &'static str, tag: &'static str, map: (usize, usize)) -> Token {
    let mut token = Token::new(kind, tag, 1);
    token.map = Some(map);
    token
}

fn cell(state: &mut State<'_, '_>, head: bool, align: &str, content: String, line: usize) {
    let (open, close, tag) = if head {
        ("th_open", "th_close", "th")
    } else {
        ("td_open", "td_close", "td")
    };
    let mut token = Token::new(open, tag, 1);
    if !align.is_empty() {
        token.set_attr("style", Attr::Text(format!("text-align:{align}")));
    }
    state.push(token);
    let mut token = Token::new("inline", "", 0);
    token.map = Some((line, line + 1));
    token.content = content;
    token.children = Some(Vec::new());
    state.push(token);
    state.push(Token::new(close, tag, -1));
}

fn head_row(state: &mut State<'_, '_>, header: &Header, start: usize) {
    state.push(mapped("thead_open", "thead", (start, start + 1)));
    state.push(mapped("tr_open", "tr", (start, start + 1)));
    for (column, align) in header.columns.iter().zip(&header.aligns) {
        cell(state, true, align, md_trim(column).to_owned(), start);
    }
    state.push(Token::new("tr_close", "tr", -1));
    state.push(Token::new("thead_close", "thead", -1));
}

fn body_row(
    state: &mut State<'_, '_>,
    header: &Header,
    columns: &[String],
    line: usize,
) -> Outcome<()> {
    state.push(mapped("tr_open", "tr", (line, line + 1)));
    for (i, align) in header.aligns.iter().enumerate() {
        state.context.watch.step()?;
        let content = columns.get(i).map_or("", |c| md_trim(c)).to_owned();
        cell(state, false, align, content, line);
    }
    state.push(Token::new("tr_close", "tr", -1));
    Ok(())
}

/// The rows under the head. Gives the line after the table and where `tbody_open` is.
fn body(
    state: &mut State<'_, '_>,
    header: &Header,
    start: usize,
    end: usize,
) -> Outcome<(usize, Option<usize>)> {
    let mut filled = 0;
    let mut next = start + 2;
    let mut opened = None;
    while next < end {
        state.context.watch.step()?;
        if state.line_info(next).indent < state.blk_indent
            || interrupts(state, Chain::Quote, next, end)?
        {
            break;
        }
        let line = md_trim(line_text(state, next));
        if line.is_empty() || state.is_code_block(next) {
            break;
        }
        let columns = cells_of(line);
        filled += header.aligns.len() as i64 - columns.len() as i64;
        if filled > MAX_AUTOCOMPLETED_CELLS {
            break;
        }
        if opened.is_none() {
            opened = Some(state.tokens.len());
            state.push(mapped("tbody_open", "tbody", (start + 2, 0)));
        }
        body_row(state, header, &columns, next)?;
        next += 1;
    }
    Ok((next, opened))
}

pub fn table(state: &mut State<'_, '_>, start: usize, end: usize, silent: bool) -> Outcome<bool> {
    let Some(header) = header(state, start, end) else {
        return Ok(false);
    };
    if silent {
        return Ok(true);
    }
    let parent = state.parent;
    state.parent = Parent::Table;
    let at = state.tokens.len();
    state.push(mapped("table_open", "table", (start, 0)));
    head_row(state, &header, start);
    let (next, opened) = body(state, &header, start, end)?;
    if let Some(opened) = opened {
        state.push(Token::new("tbody_close", "tbody", -1));
        if let Some(token) = state.tokens.get_mut(opened) {
            token.map = Some((start + 2, next));
        }
    }
    state.push(Token::new("table_close", "table", -1));
    if let Some(token) = state.tokens.get_mut(at) {
        token.map = Some((start, next));
    }
    state.parent = parent;
    state.line = next;
    Ok(true)
}
