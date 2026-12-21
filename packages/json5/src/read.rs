//! Python entry point for parsing JSON5 strings.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyInt, PySlice, PyString};

use crate::convert::Hooks;
use crate::cursor::{Cursor, Stop};
use crate::depth;
use crate::document::{self, Node, Rules};

const INITIAL_WINDOW: usize = 4096;

type ParseTuple<'py> = (Bound<'py, PyAny>, Bound<'py, PyAny>, usize);

struct Source<'a, 'py> {
    full: &'a Bound<'py, PyString>,
    start: usize,
    total: usize,
}

struct Parsed<'a> {
    outcome: Result<Node<'a>, Stop>,
    pos: usize,
    farthest: usize,
    reached_end: bool,
}

/// Do the same as `json5.parse`, or return None to let the original code run.
#[pyfunction]
pub fn parse<'py>(
    s: &Bound<'py, PyAny>,
    start: &Bound<'py, PyAny>,
    rules: Rules,
    hooks: Hooks<'py>,
) -> PyResult<Option<ParseTuple<'py>>> {
    match extract_source(s, start)? {
        Some(source) => {
            let Some(_levels) = depth::enter(depth::CALL) else {
                return Ok(None);
            };
            parse_with_windows(s.py(), &source, &rules, &hooks)
        }
        None => Ok(None),
    }
}

fn extract_source<'a, 'py>(
    s: &'a Bound<'py, PyAny>,
    start: &Bound<'py, PyAny>,
) -> PyResult<Option<Source<'a, 'py>>> {
    let Ok(full) = s.cast_exact::<PyString>() else {
        return Ok(None);
    };
    let Ok(start_int) = start.cast_exact::<PyInt>() else {
        return Ok(None);
    };
    let Ok(start) = start_int.extract::<usize>() else {
        return Ok(None);
    };
    let total = full.len()?;
    if start > total {
        return Ok(None);
    }
    Ok(Some(Source { full, start, total }))
}

fn parse_with_windows<'py>(
    py: Python<'py>,
    source: &Source<'_, 'py>,
    rules: &Rules,
    hooks: &Hooks<'py>,
) -> PyResult<Option<ParseTuple<'py>>> {
    let mut window = if rules.consume_trailing {
        source.total.saturating_sub(source.start)
    } else {
        INITIAL_WINDOW
    };
    loop {
        let end = source.start.saturating_add(window).min(source.total);
        let slice = slice_string(py, source, end)?;
        let Ok(text) = slice.to_cow() else {
            return Ok(None);
        };
        let src: &str = &text;
        let parsed = py.detach(|| run_parser(src, rules));
        if end < source.total
            && parsed.reached_end
            && !matches!(parsed.outcome, Err(Stop::Python(_)))
        {
            window = window.saturating_mul(8);
            continue;
        }
        return finish(py, source, src, parsed, hooks);
    }
}

fn slice_string<'py>(
    py: Python<'py>,
    source: &Source<'_, 'py>,
    end: usize,
) -> PyResult<Bound<'py, PyString>> {
    if source.start == 0 && end == source.total {
        return Ok(source.full.clone());
    }
    let slice = PySlice::new(py, source.start.try_into()?, end.try_into()?, 1);
    Ok(source.full.as_any().get_item(&slice)?.cast_into()?)
}

fn run_parser<'a>(src: &'a str, rules: &Rules) -> Parsed<'a> {
    let mut cur = Cursor::new(src);
    let outcome = document::document(&mut cur, rules);
    Parsed {
        outcome,
        pos: cur.pos(),
        farthest: cur.farthest(),
        reached_end: cur.reached_end(),
    }
}

fn finish<'py>(
    py: Python<'py>,
    source: &Source<'_, 'py>,
    src: &str,
    parsed: Parsed<'_>,
    hooks: &Hooks<'py>,
) -> PyResult<Option<ParseTuple<'py>>> {
    match parsed.outcome {
        Ok(node) => {
            let pos = source.start + char_count(src.get(..parsed.pos).unwrap_or_default());
            match hooks.convert(py, &node) {
                Ok(value) => Ok(Some((value, py.None().into_bound(py), pos))),
                Err(err) if err.is_instance_of::<PyValueError>(py) => {
                    let message = err.value(py).str()?.into_any();
                    Ok(Some((py.None().into_bound(py), message, pos)))
                }
                Err(err) => Err(err),
            }
        }
        Err(Stop::Syntax) => {
            let prefix = src.get(..parsed.farthest).unwrap_or_default();
            let err_pos = source.start + char_count(prefix);
            syntax_error(py, source, err_pos)
        }
        Err(Stop::TooDeep) => Ok(None),
        Err(Stop::Python(err)) => Err(err),
    }
}

fn syntax_error<'py>(
    py: Python<'py>,
    source: &Source<'_, 'py>,
    offset: usize,
) -> PyResult<Option<ParseTuple<'py>>> {
    let (line, col) = line_and_col(source.full, offset)?;
    let message = if offset == source.total {
        format!("<string>:{line} Unexpected end of input at column {col}")
    } else {
        let item = source.full.as_any().get_item(offset)?;
        let ch_obj: Bound<'py, PyString> = item.cast_into()?;
        let Ok(ch) = ch_obj.to_cow() else {
            return Ok(None);
        };
        format!("<string>:{line} Unexpected \"{ch}\" at column {col}")
    };
    let msg = PyString::new(py, &message).into_any();
    Ok(Some((py.None().into_bound(py), msg, offset)))
}

fn line_and_col(s: &Bound<'_, PyString>, offset: usize) -> PyResult<(usize, usize)> {
    let newlines: usize = s.call_method1("count", ("\n", 0, offset))?.extract()?;
    let last: isize = s.call_method1("rfind", ("\n", 0, offset))?.extract()?;
    let col = match usize::try_from(last) {
        Ok(pos) => offset.saturating_sub(pos),
        Err(_) => offset + 1,
    };
    Ok((newlines + 1, col))
}

fn char_count(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.chars().count()
    }
}
