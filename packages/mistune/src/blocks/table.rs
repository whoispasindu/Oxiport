//! Tables, `plugins/table.py`.

use super::State;
use crate::text::{line_end, part, strip};
use crate::token::{Align, Attrs, Kind, Token};

/// `parse_table`.
pub fn table(state: &mut State<'_>, end: usize) -> Option<usize> {
    let src = state.src;
    let header = piped_row(part(src, state.cursor..end))?;
    let align_end = line_end(src, end);
    let align = piped_row(part(src, end..align_end))?;
    let Some((head, aligns)) = table_head(header, align) else {
        return Some(add_invalid(state, align_end));
    };
    let mut rows = Vec::new();
    let mut pos = align_end;
    while pos < src.len() {
        let next = line_end(src, pos);
        let Some(text) = piped_row(part(src, pos..next)) else {
            break;
        };
        let Some(row) = table_row(text, &aligns) else {
            return Some(add_invalid(state, next));
        };
        rows.push(row);
        pos = next;
    }
    add_table(state, head, rows);
    Some(pos)
}

/// `parse_nptable`.
pub fn np_table(state: &mut State<'_>, end: usize) -> Option<usize> {
    let src = state.src;
    let header = plain_row(part(src, state.cursor..end))?;
    let mut pos = line_end(src, end);
    let align = plain_row(part(src, end..pos))?;
    let (head, aligns) = table_head(header, align)?;
    let mut rows = Vec::new();
    while pos < src.len() {
        let next = line_end(src, pos);
        let Some(text) = plain_row(part(src, pos..next)) else {
            break;
        };
        rows.push(table_row(text, &aligns)?);
        pos = next;
    }
    add_table(state, head, rows);
    Some(pos)
}

fn add_table(state: &mut State<'_>, head: Token, rows: Vec<Token>) {
    let children = vec![head, Token::parent(Kind::TableBody, rows)];
    state.tokens.push(Token::parent(Kind::Table, children));
}

/// `_parse_invalid_pipe_table`.
fn add_invalid(state: &mut State<'_>, start: usize) -> usize {
    let src = state.src;
    let mut pos = start;
    while pos < src.len() {
        let next = line_end(src, pos);
        if piped_row(part(src, pos..next)).is_none() {
            break;
        }
        pos = next;
    }
    state.add_paragraph(part(src, state.cursor..pos));
    pos
}

fn trimmed(line: &str) -> &str {
    line.trim_end_matches('\n').trim_end_matches([' ', '\t'])
}

/// `_strip_pipe_table_row`.
fn piped_row(line: &str) -> Option<&str> {
    let text = trimmed(line).trim_start_matches(' ').strip_prefix('|')?;
    if text.is_empty() {
        Some(text)
    } else {
        text.strip_suffix('|')
    }
}

/// `_strip_table_line`.
fn plain_row(line: &str) -> Option<&str> {
    Some(trimmed(line)).filter(|text| text.contains('|'))
}

/// `_split_table_cells`.
fn cells(text: &str) -> Vec<&str> {
    let mut cells = Vec::new();
    let mut start = 0;
    let mut is_escaped = false;
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'|' && !is_escaped {
            cells.push(strip(part(text, start..index)));
            start = index + 1;
        }
        is_escaped = byte == b'\\' && !is_escaped;
    }
    cells.push(strip(part(text, start..text.len())));
    cells
}

/// The alignment of a column, or nothing if this is not the second line of a table.
fn align(cell: &str) -> Option<Option<Align>> {
    let inner = cell.strip_prefix(':').unwrap_or(cell);
    let dashes = inner.strip_suffix(':').unwrap_or(inner);
    if cell.is_empty() {
        return Some(None);
    }
    if dashes.is_empty() || !dashes.bytes().all(|byte| byte == b'-') {
        return None;
    }
    Some(match (cell.starts_with(':'), cell.ends_with(':')) {
        (true, true) => Some(Align::Center),
        (true, false) => Some(Align::Left),
        (false, true) => Some(Align::Right),
        (false, false) => None,
    })
}

fn cell(text: &str, align: Option<Align>, is_head: bool) -> Token {
    Token::text(Kind::TableCell, text).with(Attrs::Cell { align, is_head })
}

/// `_process_thead`.
fn table_head(header: &str, line: &str) -> Option<(Token, Vec<Option<Align>>)> {
    let headers = cells(header);
    let aligns = cells(line);
    if headers.len() != aligns.len() {
        return None;
    }
    let aligns: Vec<_> = aligns.into_iter().map(align).collect::<Option<_>>()?;
    let pairs = headers.iter().zip(&aligns);
    let children = pairs.map(|(text, &align)| cell(text, align, true));
    Some((Token::parent(Kind::TableHead, children.collect()), aligns))
}

/// `_process_row`.
fn table_row(text: &str, aligns: &[Option<Align>]) -> Option<Token> {
    let cells = cells(text);
    if cells.len() != aligns.len() {
        return None;
    }
    let pairs = cells.iter().zip(aligns);
    let children = pairs.map(|(text, &align)| cell(text, align, false));
    Some(Token::parent(Kind::TableRow, children.collect()))
}
