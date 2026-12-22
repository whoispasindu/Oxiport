//! Wraps long texts.

use crate::ansi::may_have_codes;
use crate::cell::{Cell, Text};
use crate::input::Row;
use crate::number::{Number, read};
use crate::options::{PerColumn, Widths};
use crate::original::Original;
use crate::stop::Outcome;
use crate::text::{is_space, split_lines, strip};
use crate::value::{Kind, is_number, text_kind};
use crate::width::Ruler;

/// Wraps the cells of rows.
pub struct Wrapper<'a, 'py> {
    /// Handles unusual texts.
    pub original: &'a Original<'py>,
    /// Measures the texts.
    pub ruler: Ruler<'py>,
    /// Whether to break long words, and whether to break words at hyphens.
    pub breaks: (bool, bool),
    /// The text for `None`.
    pub missing: &'a PerColumn<Text>,
    /// The same as the caller gave it.
    pub missing_argument: &'a pyo3::Bound<'py, pyo3::PyAny>,
}

impl<'py> Wrapper<'_, 'py> {
    /// Wraps a row. Cells without a width and without a flag for numbers are left out.
    pub fn wrap_row(
        &self,
        row: Row<'py>,
        widths: &Widths,
        columns: usize,
        numbers: &[bool],
    ) -> Outcome<Row<'py>> {
        let count = match widths {
            Some(PerColumn::Each(widths)) => widths.len().max(columns),
            _ => columns,
        };
        let cells = row.into_iter().zip(numbers).take(count).enumerate();
        let wrap = |(index, (cell, parses_number)): (usize, (Cell<'py>, &bool))| match widths
            .as_ref()
            .and_then(|widths| widths.get(index))
            .copied()
            .flatten()
        {
            Some(width) => self.wrap_cell(cell, width, *parses_number),
            None => Ok(cell),
        };
        cells.map(wrap).collect()
    }

    fn wrap_cell(&self, cell: Cell<'py>, width: usize, parses_number: bool) -> Outcome<Cell<'py>> {
        if parses_number && matches!(cell, Cell::Int(_) | Cell::Float(_) | Cell::Bool(_)) {
            return Ok(cell);
        }
        let number = if let Cell::Text(text) = &cell {
            read(text)
        } else {
            Number::No
        };
        if parses_number && is_shown_number(&cell, number) {
            return Ok(cell);
        }
        let wrapped = self
            .usual_text(&cell, number)
            .and_then(|text| self.wrap_text(&text, width));
        match wrapped {
            Some(text) => Ok(Cell::Text(Text::Owned(text))),
            None => self.original.wrap(
                &cell,
                width,
                parses_number,
                self.missing_argument,
                self.breaks,
            ),
        }
    }

    fn usual_text(&self, cell: &Cell<'py>, number: Number) -> Option<String> {
        let text = match cell {
            Cell::Missing => match self.missing {
                PerColumn::Same(missing) => missing.to_string(),
                PerColumn::Each(_) => return None,
            },
            Cell::Text(_) if number == Number::Unsure => return None,
            Cell::Text(text) if is_shown_number(cell, number) => text.to_string(),
            Cell::Text(text) => match text_kind(text, true)? {
                Kind::Bool => "True".to_owned(),
                Kind::Missing | Kind::Text => text.to_string(),
                _ => return None,
            },
            _ => cell.text()?,
        };
        (!may_have_codes(&text)).then_some(text)
    }

    fn wrap_text(&self, text: &str, width: usize) -> Option<String> {
        let mut lines = Vec::new();
        for line in split_lines(text) {
            if !strip(line).is_empty() {
                self.ruler.usual_width(line)?;
                self.wrap_line(&expand_tabs(line), width, &mut lines)?;
            }
        }
        Some(lines.join("\n"))
    }

    /// Does what `TextWrapper.wrap` does.
    fn wrap_line(&self, text: &str, width: usize, lines: &mut Vec<String>) -> Option<()> {
        let mut chunks = split_chunks(text, self.breaks.1)?;
        chunks.reverse();
        let mut is_first = true;
        while let Some(next) = chunks.last() {
            if !is_first && is_blank(next) {
                chunks.pop();
            }
            let before = (chunks.len(), chunks.last().map_or(0, |chunk| chunk.len()));
            let mut line = self.fill_line(&mut chunks, width);
            if line.last().is_some_and(|chunk| is_blank(chunk)) {
                line.pop();
            }
            if !line.is_empty() {
                lines.push(line.concat());
                is_first = false;
            } else if before == (chunks.len(), chunks.last().map_or(0, |chunk| chunk.len()))
                && before.0 > 0
            {
                return None;
            }
        }
        Some(())
    }

    fn fill_line<'t>(&self, chunks: &mut Vec<&'t str>, width: usize) -> Vec<&'t str> {
        let mut line = Vec::new();
        let mut free = width;
        while let Some(chunk) = chunks.last() {
            let needed = self.chunk_width(chunk);
            if needed > free {
                if needed > width {
                    self.break_word(chunks, &mut line, free);
                }
                break;
            }
            free -= needed;
            line.extend(chunks.pop());
        }
        line
    }

    fn chunk_width(&self, chunk: &str) -> usize {
        self.ruler.usual_width(chunk).unwrap_or(0)
    }

    fn break_word<'t>(&self, chunks: &mut Vec<&'t str>, line: &mut Vec<&'t str>, free: usize) {
        if !self.breaks.0 || free == 0 {
            if line.is_empty() {
                line.extend(chunks.pop());
            }
            return;
        }
        let Some(word) = chunks.last_mut() else {
            return;
        };
        let mut used = 0;
        let fits = |&(_, c): &(usize, char)| {
            used += self.ruler.char_width(c);
            used <= free
        };
        let end = word
            .char_indices()
            .take_while(fits)
            .last()
            .map_or(0, |(index, c)| index + c.len_utf8());
        if let Some((start, rest)) = word.split_at_checked(end) {
            line.push(start);
            *word = rest;
        }
    }
}

fn is_shown_number(cell: &Cell<'_>, number: Number) -> bool {
    match (cell, number) {
        (_, Number::Int) => true,
        (Cell::Text(text), Number::Float(number)) => is_number(text, number),
        _ => false,
    }
}

fn is_blank(chunk: &str) -> bool {
    chunk.chars().all(is_space)
}

fn expand_tabs(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut column = 0;
    for c in line.chars() {
        let count = if c == '\t' { 8 - column % 8 } else { 1 };
        column += count;
        out.extend(std::iter::repeat_n(if c == '\t' { ' ' } else { c }, count));
    }
    out
}

/// Splits a line into words and the spaces between them, unless only Python knows how.
fn split_chunks(text: &str, breaks_hyphens: bool) -> Option<Vec<&str>> {
    let mut chunks = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.bytes().next() {
        let end = rest
            .bytes()
            .position(|byte| (byte == b' ') != (first == b' '))
            .unwrap_or(rest.len());
        let (chunk, after) = rest.split_at_checked(end)?;
        if breaks_hyphens && first != b' ' && chunk.contains('-') {
            split_hyphens(chunk, &mut chunks)?;
        } else {
            chunks.push(chunk);
        }
        rest = after;
    }
    Some(chunks)
}

fn is_letter(byte: Option<&u8>) -> bool {
    byte.is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
}

fn is_word(byte: Option<&u8>) -> bool {
    byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

fn is_word_or_mark(byte: Option<&u8>) -> bool {
    is_word(byte) || byte.is_some_and(|byte| b"!\"'&.,?".contains(byte))
}

/// Splits a word where `TextWrapper.wordsep_re` does.
fn split_hyphens<'t>(word: &'t str, chunks: &mut Vec<&'t str>) -> Option<()> {
    if !word.is_ascii() {
        return None;
    }
    let bytes = word.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        let dashes = dashes_before_word(bytes, start);
        let end = if dashes > 0 && start > 0 && is_word_or_mark(bytes.get(start - 1)) {
            start + dashes
        } else {
            word_end(bytes, start)
        };
        chunks.push(word.get(start..end)?);
        start = end;
    }
    Some(())
}

/// The number of dashes at this place, if there are at least two and a word follows.
fn dashes_before_word(bytes: &[u8], at: usize) -> usize {
    let count = bytes
        .iter()
        .skip(at)
        .take_while(|byte| **byte == b'-')
        .count();
    if count >= 2 && is_word(bytes.get(at + count)) {
        count
    } else {
        0
    }
}

fn word_end(bytes: &[u8], start: usize) -> usize {
    (start + 1..bytes.len())
        .find_map(|at| {
            if is_hyphen(bytes, at) {
                return Some(at + 1);
            }
            let is_end = is_word_or_mark(bytes.get(at - 1)) && dashes_before_word(bytes, at) > 0;
            is_end.then_some(at)
        })
        .unwrap_or(bytes.len())
}

/// Whether a word can be broken after the hyphen at this place.
fn is_hyphen(bytes: &[u8], at: usize) -> bool {
    let before = |count: usize| at.checked_sub(count).and_then(|index| bytes.get(index));
    let after = |count: usize| bytes.get(at + count);
    let follows_word = is_letter(before(1))
        && (is_letter(before(2)) || (before(2) == Some(&b'-') && is_letter(before(3))));
    let precedes_word = is_letter(after(1))
        && (is_letter(after(2)) || (after(2) == Some(&b'-') && is_letter(after(3))));
    bytes.get(at) == Some(&b'-') && follows_word && precedes_word
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_python() {
        let split = |text| split_chunks(text, true).unwrap_or_default();
        assert_eq!(
            split("goof-ball,  use -b"),
            ["goof-", "ball,", "  ", "use", " ", "-b"]
        );
        assert_eq!(
            split("well--known a--"),
            ["well", "--", "known", " ", "a--"]
        );
        assert_eq!(split("x-y-zz e-mail"), ["x-y-", "zz", " ", "e-mail"]);
        assert_eq!(
            split_chunks("goof-ball", false).unwrap_or_default(),
            ["goof-ball"]
        );
        assert!(split_chunks("caf\u{e9}-bar", true).is_none());
    }

    #[test]
    fn expands_tabs() {
        assert_eq!(expand_tabs("a\tb"), "a       b");
    }
}
