//! Literal splitting matching `_split_text_with_regex`.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyString};

use crate::stop::{Found, Stop, Watch};

/// Whether and where to keep separators when splitting.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    None,
    Start,
    End,
}

impl Keep {
    /// Reads `_keep_separator` from a Python object.
    pub fn from_py(value: &Bound<'_, PyAny>) -> Found<Self> {
        if let Ok(flag) = value.cast_exact::<PyBool>() {
            return Ok(if flag.is_true() {
                Self::Start
            } else {
                Self::None
            });
        }
        if let Ok(text) = value.cast_exact::<PyString>() {
            let cow = text.to_cow().map_err(|_| Stop::NotMine)?;
            return Ok(match cow.as_ref() {
                "" => Self::None,
                "end" => Self::End,
                _ => Self::Start,
            });
        }
        Err(Stop::NotMine)
    }

    /// Whether the separator is kept on the resulting pieces.
    pub fn is_kept(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// A piece of text with an optionally cached length.
pub struct Piece<'t> {
    pub text: Cow<'t, str>,
    pub length: Option<i64>,
}

impl<'t> Piece<'t> {
    /// Creates a piece borrowing from the input text.
    pub fn borrowed(text: &'t str) -> Self {
        Self {
            text: Cow::Borrowed(text),
            length: None,
        }
    }

    /// Creates a piece owning its text.
    pub fn owned(text: String) -> Self {
        Self {
            text: Cow::Owned(text),
            length: None,
        }
    }
}

/// Splits `text` on a literal `sep`, dropping empty pieces.
pub fn split_literal<'t>(
    text: &'t str,
    sep: &str,
    keep: Keep,
    watch: &mut Watch,
) -> Found<Vec<Piece<'t>>> {
    if sep.is_empty() {
        return split_chars(text, watch);
    }
    match keep {
        Keep::None => split_drop(text, sep, watch),
        Keep::End => split_keep_end(text, sep, watch),
        Keep::Start => split_keep_start(text, sep, watch),
    }
}

fn split_chars<'t>(text: &'t str, watch: &mut Watch) -> Found<Vec<Piece<'t>>> {
    let mut out = Vec::new();
    for (start, ch) in text.char_indices() {
        watch.step()?;
        let end = start + ch.len_utf8();
        let slice = text.get(start..end).ok_or(Stop::NotMine)?;
        out.push(Piece::borrowed(slice));
    }
    Ok(out)
}

fn split_drop<'t>(text: &'t str, sep: &str, watch: &mut Watch) -> Found<Vec<Piece<'t>>> {
    let mut out = Vec::new();
    for part in text.split(sep) {
        watch.step()?;
        if !part.is_empty() {
            out.push(Piece::borrowed(part));
        }
    }
    Ok(out)
}

fn split_keep_end<'t>(text: &'t str, sep: &str, watch: &mut Watch) -> Found<Vec<Piece<'t>>> {
    let mut out = Vec::new();
    let mut pos = 0;
    for (start, _) in text.match_indices(sep) {
        watch.step()?;
        let end = start + sep.len();
        let slice = text.get(pos..end).ok_or(Stop::NotMine)?;
        if !slice.is_empty() {
            out.push(Piece::borrowed(slice));
        }
        pos = end;
    }
    let tail = text.get(pos..).ok_or(Stop::NotMine)?;
    if !tail.is_empty() {
        out.push(Piece::borrowed(tail));
    }
    Ok(out)
}

fn split_keep_start<'t>(text: &'t str, sep: &str, watch: &mut Watch) -> Found<Vec<Piece<'t>>> {
    let mut out = Vec::new();
    let mut prev: Option<usize> = None;
    for (start, _) in text.match_indices(sep) {
        watch.step()?;
        let from = prev.unwrap_or(0);
        let slice = text.get(from..start).ok_or(Stop::NotMine)?;
        if !slice.is_empty() {
            out.push(Piece::borrowed(slice));
        }
        prev = Some(start);
    }
    let from = prev.unwrap_or(0);
    let tail = text.get(from..).ok_or(Stop::NotMine)?;
    if !tail.is_empty() {
        out.push(Piece::borrowed(tail));
    }
    Ok(out)
}
