//! Types and texts of single values.

use std::borrow::Cow;
use std::fmt::Write;
use std::ops::Range;

use crate::ansi::{may_have_codes, strip_codes};
use crate::cell::Cell;
use crate::float::{FloatFormat, write_with_commas};
use crate::number::{Number, has_thousands, read, value};
use crate::original::Original;
use crate::stop::Outcome;

/// The type of a value or a column, from the least to the most generic.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Nothing, or an empty text.
    Missing,
    /// `bool`
    Bool,
    /// `int`
    Int,
    /// `float`
    Float,
    /// `bytes`
    Bytes,
    /// `str`
    Text,
}

/// How a column writes its values.
pub struct Formats<'a> {
    float: &'a str,
    float_format: Option<FloatFormat>,
    int: &'a str,
    missing: &'a str,
}

impl<'a> Formats<'a> {
    /// Reads the format specifications.
    pub fn new(float: &'a str, int: &'a str, missing: &'a str) -> Self {
        Self {
            float,
            float_format: FloatFormat::read(float),
            int,
            missing,
        }
    }
}

/// Finds the least generic type for all values of a column.
pub fn column_kind<'a, 'py: 'a>(
    original: &Original<'py>,
    cells: impl Iterator<Item = &'a Cell<'py>>,
    parses_numbers: bool,
) -> Outcome<Kind> {
    let mut found = Kind::Bool;
    for cell in cells {
        if found < Kind::Text || matches!(cell, Cell::Other(_)) {
            found = found.max(kind(original, cell, parses_numbers)?);
        }
    }
    Ok(found)
}

fn kind<'py>(original: &Original<'py>, cell: &Cell<'py>, parses_numbers: bool) -> Outcome<Kind> {
    let known = match cell {
        Cell::Missing => Some(Kind::Missing),
        Cell::Bool(_) => Some(Kind::Bool),
        Cell::Int(_) if parses_numbers => Some(Kind::Int),
        Cell::Float(_) if parses_numbers => Some(Kind::Float),
        Cell::Int(_) | Cell::Float(_) => Some(Kind::Text),
        Cell::Text(text) => text_kind(&strip_codes(text)?, parses_numbers),
        Cell::Other(_) => None,
    };
    known.map_or_else(|| original.kind(cell, parses_numbers), Ok)
}

/// The type of a text without escape sequences, unless only Python knows it.
pub fn text_kind(text: &str, parses_numbers: bool) -> Option<Kind> {
    if text.is_empty() {
        return Some(Kind::Missing);
    }
    if matches!(text, "True" | "False") {
        return Some(Kind::Bool);
    }
    if !parses_numbers {
        return Some(Kind::Text);
    }
    Some(match read(text) {
        Number::Unsure => return None,
        Number::Int => Kind::Int,
        Number::Float(number) if is_number(text, number) => Kind::Float,
        _ if !has_thousands(text) => Kind::Text,
        _ if text.contains('.') => Kind::Float,
        _ => Kind::Int,
    })
}

/// Whether a text that `float` can read counts as a number. Numbers that are too large do not.
pub fn is_number(text: &str, number: f64) -> bool {
    number.is_finite()
        || ["inf", "-inf", "nan"]
            .iter()
            .any(|known| text.eq_ignore_ascii_case(known))
}

/// The text of a value.
pub enum Written<'a> {
    /// The value itself.
    Same(&'a str),
    /// A part of the buffer.
    Made(Range<usize>),
}

impl<'a> Written<'a> {
    /// Finds the text, which can be in this buffer.
    pub fn get(&self, buffer: &'a str) -> &'a str {
        match self {
            Self::Same(text) => text,
            Self::Made(range) => buffer.get(range.clone()).unwrap_or_default(),
        }
    }
}

/// Writes a value the way its column does. New texts go to the end of the buffer.
pub fn format<'a>(
    original: &Original<'_>,
    cell: &'a Cell<'_>,
    kind: Kind,
    formats: &Formats<'a>,
    has_codes: bool,
    buffer: &mut String,
) -> Outcome<Written<'a>> {
    let start = buffer.len();
    let is_written = match (cell, kind) {
        (Cell::Missing, _) => return Ok(Written::Same(formats.missing)),
        (Cell::Other(_), _) | (_, Kind::Bytes) => false,
        (Cell::Text(text), _) if text.is_empty() => return Ok(Written::Same("")),
        (Cell::Text(text), Kind::Int) if is_same_int(text, formats) => {
            return Ok(Written::Same(text));
        }
        (Cell::Text(_), Kind::Int) => false,
        (Cell::Text(text), Kind::Float) => write_float_text(text, formats, has_codes, buffer)?,
        (Cell::Text(text), _) => return Ok(Written::Same(text)),
        (Cell::Int(number), Kind::Int) => write_int(*number, formats, buffer),
        (Cell::Bool(_), Kind::Int) if !formats.int.is_empty() => false,
        (Cell::Int(_) | Cell::Float(_) | Cell::Bool(_), Kind::Float) => {
            formats.float_format.is_some_and(|format| {
                format.write(as_float(cell), buffer);
                true
            })
        }
        _ => cell.write(buffer),
    };
    if !is_written {
        buffer.push_str(&original.format_cell(cell, kind, formats, has_codes)?);
    }
    Ok(Written::Made(start..buffer.len()))
}

impl Original<'_> {
    fn format_cell(
        &self,
        cell: &Cell<'_>,
        kind: Kind,
        formats: &Formats<'_>,
        has_codes: bool,
    ) -> Outcome<String> {
        self.format(
            cell,
            kind,
            (formats.float, formats.int),
            formats.missing,
            has_codes,
        )
    }
}

#[expect(clippy::cast_precision_loss, reason = "Python rounds the same way")]
fn as_float(cell: &Cell<'_>) -> f64 {
    match cell {
        Cell::Float(number) => *number,
        Cell::Int(number) => *number as f64,
        Cell::Bool(flag) => f64::from(*flag),
        _ => f64::NAN,
    }
}

fn write_int(number: i64, formats: &Formats<'_>, buffer: &mut String) -> bool {
    match formats.int {
        "" | "d" => {
            let _ = write!(buffer, "{number}");
        }
        "," | ",d" => write_with_commas(&number.to_string(), buffer),
        _ => return false,
    }
    true
}

/// A text in a column of whole numbers stays as it is, but Python formats numbers in color again.
fn is_same_int(text: &str, formats: &Formats<'_>) -> bool {
    !may_have_codes(text) || (formats.int.is_empty() && is_colored_int(text))
}

fn is_colored_int(text: &str) -> bool {
    let Some((color, rest)) = text
        .strip_prefix("\x1b[")
        .and_then(|rest| rest.split_once('m'))
    else {
        return false;
    };
    let Some((number, end)) = rest.split_once("\x1b[") else {
        return false;
    };
    let is_digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    let is_plain = is_digits(number)
        && (1..=18).contains(&number.len())
        && (number == "0" || !number.starts_with('0'));
    is_plain
        && !color.is_empty()
        && is_digits(color)
        && end.strip_suffix('m').is_some_and(is_digits)
}

/// Formats a number that is a text, and tells whether that worked without Python.
fn write_float_text(
    text: &str,
    formats: &Formats<'_>,
    has_codes: bool,
    buffer: &mut String,
) -> Outcome<bool> {
    let raw = match has_codes {
        true => strip_codes(text)?,
        false if text.contains(',') => Cow::Owned(text.replace(',', "")),
        false => Cow::Borrowed(text),
    };
    let number = match read(&raw) {
        Number::Unsure => return Ok(false),
        Number::No => None,
        Number::Int | Number::Float(_) => value(&raw),
    };
    let Some(format) = formats.float_format else {
        return Ok(false);
    };
    match number {
        Some(number) if raw.len() < text.len() && has_codes => {
            let mut formatted = String::new();
            format.write(number, &mut formatted);
            buffer.push_str(&text.replace(&*raw, &formatted));
        }
        Some(number) => format.write(number, buffer),
        None if has_codes => buffer.push_str(text),
        None => buffer.push_str(&raw),
    }
    Ok(true)
}
