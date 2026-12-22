//! Cells with several lines.

use crate::align::{Align, RowAlign};
use crate::column::Aligner;
use crate::row::Piece;
use crate::stop::Outcome;
use crate::text::{char_count, push_spaces, reserve, split_breaks, split_lines};
use crate::width::{column_width, room};

impl Aligner<'_, '_> {
    /// The width of a text, or of its widest line.
    pub fn width(&self, text: &str) -> Outcome<isize> {
        if self.is_multiline {
            self.widest(text)
        } else {
            self.ruler.width(text)
        }
    }

    fn widest(&self, text: &str) -> Outcome<isize> {
        let mut widest = isize::MIN;
        for line in split_breaks(text) {
            widest = widest.max(self.ruler.width(line)?);
        }
        Ok(widest)
    }

    /// Adds spaces around all lines of the cells of a column.
    pub fn align_lines(
        &self,
        cells: Vec<&str>,
        align: Align,
        least_width: usize,
    ) -> Outcome<(Vec<String>, usize)> {
        let mut texts = Vec::with_capacity(cells.len());
        for piece in self.prepare(cells, align)? {
            let mut text = piece.text.to_owned();
            push_spaces(&mut text, piece.right);
            texts.push(text);
        }
        let mut full = least_width;
        for text in &texts {
            full = full.max(usize::try_from(self.widest(text)?).unwrap_or(0));
        }
        reserve(&mut String::new(), texts.len(), full)?;
        let mut widest = None;
        for text in &mut texts {
            *text = self.pad_lines(text, align, full)?;
            widest = widest.max(Some(self.widest(text)?));
        }
        Ok((texts, column_width(least_width, widest)?))
    }

    fn pad_lines(&self, text: &str, align: Align, full: usize) -> Outcome<String> {
        let mut out = String::new();
        let mut breaks = split_breaks(text);
        for (index, line) in split_lines(text).into_iter().enumerate() {
            let mut characters = full;
            if !self.ruler.counts_characters() {
                let Some(measured) = breaks.next() else { break };
                characters = room(full, self.ruler.width(measured)?) + char_count(measured);
            }
            if index > 0 {
                out.push('\n');
            }
            self.pad(&mut out, line, align, characters);
        }
        Ok(out)
    }

    /// Adds spaces around all lines of a header.
    pub fn align_header_lines(&self, header: &str, align: Align, width: usize) -> Outcome<String> {
        let mut out = String::new();
        for (index, line) in split_breaks(header).enumerate() {
            if index > 0 {
                out.push('\n');
            }
            let piece = self.align_header(line, align, width)?;
            push_spaces(&mut out, piece.left);
            out.push_str(line);
            push_spaces(&mut out, piece.right);
        }
        Ok(out)
    }
}

/// Splits a row into rows with one line, and fills up the shorter cells.
pub fn unstack<'a>(cells: &[&'a str], widths: &[usize], align: RowAlign) -> Vec<Vec<Piece<'a>>> {
    let cells: Vec<Vec<&str>> = cells.iter().map(|cell| split_lines(cell)).collect();
    let height = cells.iter().map(Vec::len).max().unwrap_or(0);
    let line = |row: usize| {
        let pick = |(lines, width): (&Vec<&'a str>, &usize)| {
            let free = height - lines.len();
            let above = match align {
                RowAlign::Top => 0,
                RowAlign::Center => free / 2,
                RowAlign::Bottom => free,
            };
            match row.checked_sub(above).and_then(|index| lines.get(index)) {
                Some(text) => Piece {
                    left: 0,
                    text,
                    right: 0,
                },
                None => Piece {
                    left: *width,
                    text: "",
                    right: 0,
                },
            }
        };
        cells.iter().zip(widths).map(pick).collect()
    };
    (0..height).map(line).collect()
}
