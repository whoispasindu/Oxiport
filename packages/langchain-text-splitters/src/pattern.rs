//! Separator classification, Python regex fallback helpers, and splitting runners.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::length::{AnyMeasure, CharMeasure, Measurer};
use crate::pieces::{Keep, Piece, split_literal};
use crate::stop::{Found, Stop};

/// Whether `separator` behaves as a plain literal string.
pub fn is_literal(separator: &str, is_regex: bool) -> bool {
    if !is_regex {
        return true;
    }
    !separator.bytes().any(|byte| {
        matches!(
            byte,
            b'\\'
                | b'.'
                | b'^'
                | b'$'
                | b'*'
                | b'+'
                | b'?'
                | b'{'
                | b'}'
                | b'['
                | b']'
                | b'|'
                | b'('
                | b')'
        )
    })
}

/// Whether `separator` is a zero-width look-around regex.
pub fn is_lookaround(separator: &str, is_regex: bool) -> bool {
    is_regex
        && ["(?=", "(?<!", "(?<=", "(?!"]
            .iter()
            .any(|prefix| separator.starts_with(prefix))
}

/// Tests a regex separator against `text` via Python's `re.search`.
pub fn search_regex(re_search: &Bound<'_, PyAny>, pattern: &str, text: &str) -> Found<bool> {
    let py = re_search.py();
    let found = re_search.call1((PyString::new(py, pattern), PyString::new(py, text)))?;
    Ok(!found.is_none())
}

/// Splits `text` on a regex separator via `character._split_text_with_regex`.
pub fn split_regex<'py>(
    split_fn: &Bound<'py, PyAny>,
    text: &str,
    pattern: &str,
    keep: &Bound<'py, PyAny>,
) -> Found<Vec<Piece<'static>>> {
    let py = split_fn.py();
    let kwargs = PyDict::new(py);
    kwargs.set_item(pyo3::intern!(py, "keep_separator"), keep)?;
    let result = split_fn.call(
        (PyString::new(py, text), PyString::new(py, pattern)),
        Some(&kwargs),
    )?;
    let list = result.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    let mut out = Vec::with_capacity(list.len());
    for item in list.iter() {
        let piece = item
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?
            .to_cow()
            .map_err(|_| Stop::NotMine)?
            .into_owned();
        out.push(Piece::owned(piece));
    }
    Ok(out)
}

/// Combines length measurement with separator search and splitting.
pub trait Runner: Measurer {
    /// Whether `sep` occurs in `text`.
    fn search(&mut self, sep: &str, text: &str) -> Found<bool>;

    /// Splits `text` on `sep` according to `keep`.
    fn split_by<'t>(&mut self, text: &'t str, sep: &str, keep: Keep) -> Found<Vec<Piece<'t>>>;
}

/// Pure-Rust runner for `len` with literal-only separators, safe while detached.
#[derive(Default)]
pub struct LiteralRunner {
    measure: CharMeasure,
}

impl Measurer for LiteralRunner {
    fn measure(&mut self, text: &str) -> Found<i64> {
        self.measure.measure(text)
    }

    fn step(&mut self) -> Found<()> {
        self.measure.step()
    }
}

impl Runner for LiteralRunner {
    fn search(&mut self, sep: &str, text: &str) -> Found<bool> {
        Ok(text.contains(sep))
    }

    fn split_by<'t>(&mut self, text: &'t str, sep: &str, keep: Keep) -> Found<Vec<Piece<'t>>> {
        split_literal(text, sep, keep, &mut self.measure.watch)
    }
}

/// Attached runner supporting regex separators and Python tokenizer measurers.
pub struct PyRunner<'a, 'py> {
    pub measure: AnyMeasure<'py>,
    pub is_regex: bool,
    pub re_search: &'a Bound<'py, PyAny>,
    pub split_fn: &'a Bound<'py, PyAny>,
    pub keep_py: &'a Bound<'py, PyAny>,
}

impl Measurer for PyRunner<'_, '_> {
    fn measure(&mut self, text: &str) -> Found<i64> {
        self.measure.measure(text)
    }

    fn step(&mut self) -> Found<()> {
        self.measure.step()
    }
}

impl Runner for PyRunner<'_, '_> {
    fn search(&mut self, sep: &str, text: &str) -> Found<bool> {
        if is_literal(sep, self.is_regex) {
            Ok(text.contains(sep))
        } else {
            search_regex(self.re_search, sep, text)
        }
    }

    fn split_by<'t>(&mut self, text: &'t str, sep: &str, keep: Keep) -> Found<Vec<Piece<'t>>> {
        if is_literal(sep, self.is_regex) {
            split_literal(text, sep, keep, self.measure.watch_mut())
        } else {
            split_regex(self.split_fn, text, sep, self.keep_py)
        }
    }
}
