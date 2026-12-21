//! The functions that the Python code calls. They return None for input that the original code has to handle.

use std::ops::Range;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::chars;
use crate::format;
use crate::group::{Limits, group};
use crate::lex::{Token, lex};
use crate::lexicon::Lexicon;
use crate::objects;
use crate::options::Options;
use crate::split;
use crate::stop::Stop;
use crate::tree::Tree;

/// The text in Rust, or None if it has lone surrogates.
fn read(text: &Bound<'_, PyString>) -> PyResult<Option<String>> {
    let Ok(content) = text.to_cow() else {
        return Ok(None);
    };
    chars::prepare(text, &content)?;
    Ok(Some(content.into_owned()))
}

fn or_none<T>(py: Python<'_>, result: Result<T, Stop>) -> PyResult<Option<T>> {
    result.map_or_else(|stop| stop.into_result(py), |value| Ok(Some(value)))
}

/// Cut a text into statements.
#[pyfunction]
pub fn split_text<'py>(
    text: &Bound<'py, PyString>,
    lexicon: &Lexicon,
    strip_semicolon: bool,
) -> PyResult<Option<Bound<'py, PyList>>> {
    let py = text.py();
    let Some(content) = read(text)? else {
        return Ok(None);
    };
    let found = py.detach(|| format::split_text(&content, lexicon, strip_semicolon));
    let Some(ranges) = or_none(py, found)? else {
        return Ok(None);
    };
    let statements = ranges
        .into_iter()
        .map(|range| content.get(range).unwrap_or_default());
    PyList::new(py, statements.collect::<Vec<_>>()).map(Some)
}

/// Format a text.
#[pyfunction]
pub fn format_text(
    text: &Bound<'_, PyString>,
    lexicon: &Lexicon,
    options: &Bound<'_, PyDict>,
    limits: (Option<usize>, usize),
) -> PyResult<Option<String>> {
    let py = text.py();
    let Some((content, options)) = read(text)?.zip(Options::read(options)?) else {
        return Ok(None);
    };
    let limits = Limits::from(limits);
    let done = py.detach(|| format::format(&content, lexicon, &options, limits));
    or_none(py, done)
}

/// Iterates over the `(token type, value)` pairs of a text.
#[pyclass(module = "oxiport_sqlparse._core")]
pub struct Tokens {
    text: String,
    tokens: std::vec::IntoIter<Token>,
}

/// Cut a text into tokens.
#[pyfunction]
pub fn tokenize(text: &Bound<'_, PyString>, lexicon: &Lexicon) -> PyResult<Option<Tokens>> {
    let py = text.py();
    let Some(text) = read(text)? else {
        return Ok(None);
    };
    let tokens = or_none(py, py.detach(|| lex(&text, lexicon)))?;
    Ok(tokens.map(|tokens| Tokens {
        text,
        tokens: tokens.into_iter(),
    }))
}

#[pymethods]
impl Tokens {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__<'py>(
        &mut self,
        py: Python<'py>,
    ) -> PyResult<Option<(Bound<'py, PyAny>, Bound<'py, PyString>)>> {
        let Some(token) = self.tokens.next() else {
            return Ok(None);
        };
        let value = self.text.get(token.start..token.end).unwrap_or_default();
        Ok(Some((token.kind.to_py(py)?, PyString::new(py, value))))
    }
}

/// The statements of a text.
#[pyclass(module = "oxiport_sqlparse._core")]
pub struct Statements {
    text: String,
    tokens: Vec<Token>,
    ranges: std::vec::IntoIter<Range<usize>>,
}

/// Cut a text into statements.
#[pyfunction]
pub fn statements(text: &Bound<'_, PyString>, lexicon: &Lexicon) -> PyResult<Option<Statements>> {
    let py = text.py();
    let Some(text) = read(text)? else {
        return Ok(None);
    };
    let found = py.detach(|| {
        let tokens = lex(&text, lexicon)?;
        let ranges = split::split(&text, &tokens).into_iter();
        Ok((tokens, ranges))
    });
    let found = or_none(py, found)?;
    Ok(found.map(|(tokens, ranges)| Statements {
        text,
        tokens,
        ranges,
    }))
}

#[pymethods]
impl Statements {
    /// The next `Statement` and whether it is grouped, which needs limits.
    #[pyo3(signature = (limits))]
    fn next<'py>(
        &mut self,
        py: Python<'py>,
        limits: Option<(Option<usize>, usize)>,
    ) -> PyResult<Option<(Bound<'py, PyAny>, bool)>> {
        let Some(range) = self.ranges.next() else {
            return Ok(None);
        };
        let tokens = self.tokens.get(range).unwrap_or_default();
        let mut tree = Tree::new(&self.text, tokens);
        if let Some(limits) = limits {
            let grouped = py.detach(|| group(&mut tree, Limits::from(limits)));
            if or_none(py, grouped)?.is_some() {
                return Ok(Some((objects::statement(py, &tree)?, true)));
            }
            tree = Tree::new(&self.text, tokens);
        }
        Ok(Some((objects::statement(py, &tree)?, false)))
    }
}
