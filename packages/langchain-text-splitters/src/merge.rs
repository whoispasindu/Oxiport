//! Merging small pieces into chunks, matching `TextSplitter._merge_splits`.

use std::borrow::Cow;
use std::collections::VecDeque;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt, PyList, PyString};

use crate::length::{AnyMeasure, CharMeasure, LengthKind, Lengths, Measurer};
use crate::pieces::Piece;
use crate::space;
use crate::stop::{Found, Stop};
use crate::text;

const WARNING_TEXT: &str = "Created a chunk of size %d, which is longer than the specified %d";
/// Minimum total characters for releasing the GIL on pure-Rust paths.
pub const LONG: usize = 20_000;
/// How many Python strings are built between Ctrl+C checks.
const SIGNALS: usize = 1024;

/// Chunk sizing options read from a `TextSplitter`.
#[derive(Clone, Copy)]
pub struct MergeConfig {
    pub chunk_size: i64,
    pub chunk_overlap: i64,
    pub strip_whitespace: bool,
}

impl MergeConfig {
    /// Reads `_chunk_size`, `_chunk_overlap`, and `_strip_whitespace` from `me`.
    pub fn from_py(me: &Bound<'_, PyAny>) -> Found<Self> {
        let py = me.py();
        let chunk_size = read_i64(me, pyo3::intern!(py, "_chunk_size"))?;
        let chunk_overlap = read_i64(me, pyo3::intern!(py, "_chunk_overlap"))?;
        if chunk_overlap < 0 {
            return Err(Stop::NotMine);
        }
        let Ok(strip_obj) = me.getattr(pyo3::intern!(py, "_strip_whitespace")) else {
            return Err(Stop::NotMine);
        };
        let strip_whitespace = strip_obj
            .cast_exact::<PyBool>()
            .map_err(|_| Stop::NotMine)?
            .is_true();
        Ok(Self {
            chunk_size,
            chunk_overlap,
            strip_whitespace,
        })
    }
}

fn read_i64(me: &Bound<'_, PyAny>, name: &Bound<'_, PyString>) -> Found<i64> {
    let Ok(obj) = me.getattr(name) else {
        return Err(Stop::NotMine);
    };
    obj.cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<i64>()
        .map_err(|_| Stop::NotMine)
}

fn add(a: i64, b: i64) -> Found<i64> {
    a.checked_add(b).ok_or(Stop::NotMine)
}

fn sub(a: i64, b: i64) -> Found<i64> {
    a.checked_sub(b).ok_or(Stop::NotMine)
}

fn emit_warnings(logger: &Bound<'_, PyAny>, warnings: &[i64], chunk_size: i64) -> PyResult<()> {
    let py = logger.py();
    let method = pyo3::intern!(py, "warning");
    for &total in warnings {
        logger.call_method1(method, (WARNING_TEXT, total, chunk_size))?;
    }
    Ok(())
}

/// Emits deferred warnings on completion or error, then builds the Python list.
pub fn finish_chunks<'py>(
    py: Python<'py>,
    logger: &Bound<'py, PyAny>,
    chunk_size: i64,
    warnings: &[i64],
    result: Found<Vec<String>>,
) -> Found<Bound<'py, PyList>> {
    match result {
        Ok(chunks) => {
            emit_warnings(logger, warnings, chunk_size)?;
            let out = PyList::empty(py);
            for (index, chunk) in chunks.into_iter().enumerate() {
                if index.is_multiple_of(SIGNALS) && index > 0 {
                    py.check_signals()?;
                }
                out.append(PyString::new(py, &chunk))?;
            }
            Ok(out)
        }
        Err(Stop::Raised(err)) => {
            emit_warnings(logger, warnings, chunk_size)?;
            Err(Stop::Raised(err))
        }
        Err(Stop::NotMine) => Err(Stop::NotMine),
    }
}

/// Implements `TextSplitter._merge_splits` for an exact list of exact strings.
pub fn merge_py<'py>(
    lengths: &Lengths,
    logger: &Bound<'py, PyAny>,
    me: &Bound<'py, PyAny>,
    splits: &Bound<'py, PyAny>,
    separator: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyList>> {
    let py = me.py();
    let list = splits.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    let sep_str = separator
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    let sep = text::read(sep_str)?;
    let config = MergeConfig::from_py(me)?;
    let kind = lengths.classify(me)?;
    let mut items = Vec::with_capacity(list.len());
    let mut total_chars = 0usize;
    for item in list.iter() {
        let s = item
            .cast_into_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        total_chars = total_chars.saturating_add(s.len()?);
        items.push(s);
    }
    let (result, warnings) = run_merge(py, &items, &sep, total_chars, config, kind)?;
    finish_chunks(py, logger, config.chunk_size, &warnings, result)
}

fn run_merge(
    py: Python<'_>,
    items: &[Bound<'_, PyString>],
    sep: &str,
    total_chars: usize,
    config: MergeConfig,
    kind: LengthKind<'_>,
) -> Found<(Found<Vec<String>>, Vec<i64>)> {
    if matches!(kind, LengthKind::BuiltinLen) && total_chars >= LONG {
        let texts = items
            .iter()
            .map(text::read_owned)
            .collect::<Found<Vec<_>>>()?;
        let sep_owned = sep.to_owned();
        return Ok(py.detach(move || {
            let pieces = texts.into_iter().map(Piece::owned).collect();
            let mut measurer = CharMeasure::default();
            let mut warnings = Vec::new();
            let res = merge_splits(pieces, &sep_owned, config, &mut measurer, &mut warnings);
            (res, warnings)
        }));
    }
    let cows = items
        .iter()
        .map(|s| text::read(s))
        .collect::<Found<Vec<_>>>()?;
    let pieces = cows.iter().map(|c| Piece::borrowed(c.as_ref())).collect();
    let mut measurer = AnyMeasure::from_kind(kind);
    let mut warnings = Vec::new();
    let res = merge_splits(pieces, sep, config, &mut measurer, &mut warnings);
    Ok((res, warnings))
}

/// Combines `pieces` into chunks using `separator` and `config`.
pub fn merge_splits<'t, M: Measurer>(
    pieces: Vec<Piece<'t>>,
    separator: &str,
    config: MergeConfig,
    measurer: &mut M,
    warnings: &mut Vec<i64>,
) -> Found<Vec<String>> {
    let sep_len = measurer.measure(separator)?;
    let mut docs = Vec::new();
    let mut current: VecDeque<(Cow<'t, str>, i64)> = VecDeque::new();
    let mut total: i64 = 0;

    for piece in pieces {
        measurer.step()?;
        let len = match piece.length {
            Some(known) => known,
            None => measurer.measure(&piece.text)?,
        };
        let next = add(
            add(total, len)?,
            if current.is_empty() { 0 } else { sep_len },
        )?;
        if next > config.chunk_size {
            if total > config.chunk_size {
                warnings.push(total);
            }
            if !current.is_empty() {
                if let Some(doc) = join_docs(&current, separator, config.strip_whitespace) {
                    docs.push(doc);
                }
                total = pop_to_fit(&mut current, total, len, sep_len, config, measurer)?;
            }
        }
        let sep_add = if current.is_empty() { 0 } else { sep_len };
        current.push_back((piece.text, len));
        total = add(total, add(len, sep_add)?)?;
    }

    if let Some(doc) = join_docs(&current, separator, config.strip_whitespace) {
        docs.push(doc);
    }
    Ok(docs)
}

fn should_pop(
    total: i64,
    len: i64,
    sep_len: i64,
    has_docs: bool,
    config: MergeConfig,
) -> Found<bool> {
    if total > config.chunk_overlap {
        return Ok(true);
    }
    let next = add(add(total, len)?, if has_docs { sep_len } else { 0 })?;
    Ok(next > config.chunk_size && total > 0)
}

fn pop_to_fit<M: Measurer>(
    current: &mut VecDeque<(Cow<'_, str>, i64)>,
    mut total: i64,
    len: i64,
    sep_len: i64,
    config: MergeConfig,
    measurer: &mut M,
) -> Found<i64> {
    while should_pop(total, len, sep_len, !current.is_empty(), config)? {
        measurer.step()?;
        let has_more = current.len() > 1;
        let Some((_, first_len)) = current.pop_front() else {
            return Err(Stop::NotMine);
        };
        let delta = add(first_len, if has_more { sep_len } else { 0 })?;
        total = sub(total, delta)?;
    }
    Ok(total)
}

fn join_docs(
    docs: &VecDeque<(Cow<'_, str>, i64)>,
    separator: &str,
    strip_whitespace: bool,
) -> Option<String> {
    if docs.is_empty() {
        return None;
    }
    if docs.len() == 1
        && let Some((only, _)) = docs.front()
    {
        let text = if strip_whitespace {
            space::strip(only)
        } else {
            only.as_ref()
        };
        return (!text.is_empty()).then(|| text.to_owned());
    }
    let cap = docs.iter().map(|(s, _)| s.len()).sum::<usize>()
        + separator.len().saturating_mul(docs.len().saturating_sub(1));
    let mut joined = String::with_capacity(cap);
    for (index, (part, _)) in docs.iter().enumerate() {
        if index > 0 {
            joined.push_str(separator);
        }
        joined.push_str(part);
    }
    finalize_doc(joined, strip_whitespace)
}

fn finalize_doc(joined: String, strip_whitespace: bool) -> Option<String> {
    if !strip_whitespace {
        return (!joined.is_empty()).then_some(joined);
    }
    let trimmed = space::strip(&joined);
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.len() == joined.len() {
        Some(joined)
    } else {
        Some(trimmed.to_owned())
    }
}
