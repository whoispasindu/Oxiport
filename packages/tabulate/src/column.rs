//! Alignment of cells with one line.

use std::borrow::Cow;

use crate::align::Align;
use crate::ansi::strip_codes;
use crate::number::{Number, has_thousands, read};
use crate::original::Original;
use crate::row::Piece;
use crate::stop::Outcome;
use crate::text::{char_count, push_spaces, strip};
use crate::value::is_number;
use crate::width::{Ruler, column_width, room, signed};

/// What the alignment of all columns depends on.
pub struct Aligner<'a, 'py> {
    /// Handles unusual numbers.
    pub original: &'a Original<'py>,
    /// Measures the texts.
    pub ruler: Ruler<'py>,
    /// Whether spaces around texts stay.
    pub keeps_spaces: bool,
    /// Whether there are escape sequences in the table.
    pub has_codes: bool,
    /// Whether cells can have several lines.
    pub is_multiline: bool,
}

impl Aligner<'_, '_> {
    /// Adds spaces around the texts of a column, and returns them with the width of the column.
    pub fn align<'t>(
        &self,
        cells: Vec<&'t str>,
        align: Align,
        least_width: usize,
    ) -> Outcome<(Vec<Piece<'t>>, usize)> {
        let mut pieces = self.prepare(cells, align)?;
        let mut sums = Vec::with_capacity(pieces.len());
        let mut widths = Vec::with_capacity(pieces.len());
        for piece in &pieces {
            let sum = self.ruler.sum(piece.text)?;
            widths.push(self.piece_width(piece, sum)?);
            sums.push(sum);
        }
        let widest = widths
            .iter()
            .copied()
            .max()
            .and_then(|width| usize::try_from(width).ok());
        let full = least_width.max(widest.unwrap_or(0));
        let mut widest = None;
        for ((piece, width), sum) in pieces.iter_mut().zip(widths).zip(sums) {
            let (left, right) = place(align, room(full, width));
            piece.left += left;
            piece.right += right;
            widest = widest.max(Some(self.piece_width(piece, sum)?));
        }
        Ok((pieces, column_width(least_width, widest)?))
    }

    /// The width with all spaces. Some marks are wider next to a space, so only usual texts can be added up.
    fn piece_width(&self, piece: &Piece<'_>, sum: Option<usize>) -> Outcome<isize> {
        if let Some(sum) = sum {
            return Ok(signed(piece.left + sum + piece.right));
        }
        let mut text = String::new();
        piece.write(&mut text, 0);
        self.ruler.width(&text)
    }

    /// Strips the texts, or adds the spaces that bring the decimal points into one line.
    pub fn prepare<'t>(&self, cells: Vec<&'t str>, align: Align) -> Outcome<Vec<Piece<'t>>> {
        let piece = |text| Piece {
            left: 0,
            text,
            right: 0,
        };
        if align == Align::Decimal {
            let decimals = cells
                .iter()
                .map(|text| self.decimals(text))
                .collect::<Outcome<Vec<_>>>()?;
            let most = decimals.iter().copied().max().unwrap_or(0);
            let missing = decimals
                .iter()
                .map(|count| usize::try_from(most - count).unwrap_or(0));
            return Ok(cells
                .into_iter()
                .zip(missing)
                .map(|(text, right)| Piece {
                    left: 0,
                    text,
                    right,
                })
                .collect());
        }
        if align == Align::Off || self.keeps_spaces {
            return Ok(cells.into_iter().map(piece).collect());
        }
        Ok(cells.into_iter().map(strip).map(piece).collect())
    }

    /// Does what `_afterpoint` does: the number of characters after the decimal point.
    fn decimals(&self, text: &str) -> Outcome<i64> {
        let text = if self.has_codes {
            strip_codes(text)?
        } else {
            Cow::Borrowed(text)
        };
        let is_float = match read(&text) {
            Number::Unsure => return self.original.decimals(&text),
            Number::Int => false,
            Number::Float(number) if is_number(&text, number) => true,
            _ => has_thousands(&text),
        };
        let point = text
            .rfind('.')
            .or_else(|| text.rfind(['e', 'E']))
            .filter(|_| is_float);
        Ok(point
            .and_then(|point| i64::try_from(text.len() - point - 1).ok())
            .unwrap_or(-1))
    }

    /// Adds spaces around a header.
    pub fn align_header<'t>(
        &self,
        header: &'t str,
        align: Align,
        width: usize,
    ) -> Outcome<Piece<'t>> {
        let room = room(width, self.ruler.width(header)?);
        let (left, right) = match align {
            Align::Left | Align::Center | Align::Off => place(align, room),
            _ => (room, 0),
        };
        Ok(Piece {
            left,
            text: header,
            right,
        })
    }

    /// Adds spaces up to a number of characters.
    pub fn pad(&self, out: &mut String, text: &str, align: Align, characters: usize) {
        let (left, right) = place(align, characters.saturating_sub(char_count(text)));
        push_spaces(out, left);
        out.push_str(text);
        push_spaces(out, right);
    }
}

/// Splits the free space of a cell between its left and its right side.
fn place(align: Align, room: usize) -> (usize, usize) {
    match align {
        Align::Off => (0, 0),
        Align::Right | Align::Decimal => (room, 0),
        Align::Center => (room / 2, room - room / 2),
        _ => (0, room),
    }
}
