//! Validation and extraction of hypotheses, references, and scalar options from Python.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};

use crate::stop::{Found, Stop};

const MAX_BETA_INT: u64 = 10_000_000;

/// Declines when `me.__dict__` contains any watched method or class attribute name.
pub fn check_no_shadow(me: &Bound<'_, PyAny>, names: &[&str]) -> Found<()> {
    let py = me.py();
    let dict = me
        .getattr(intern!(py, "__dict__"))
        .map_err(|_| Stop::NotMine)?;
    let dict = dict.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
    for &name in names {
        if dict.contains(PyString::intern(py, name))? {
            return Err(Stop::NotMine);
        }
    }
    Ok(())
}

/// Reads an exact Python `bool`.
pub fn exact_bool(obj: &Bound<'_, PyAny>) -> Found<bool> {
    Ok(obj
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true())
}

/// Reads an exact Python `int` (not `bool`) in `0..=max`.
pub fn exact_usize(obj: &Bound<'_, PyAny>, max: usize) -> Found<usize> {
    let val: i64 = obj
        .cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract()
        .map_err(|_| Stop::NotMine)?;
    if val < 0 || val as usize > max {
        return Err(Stop::NotMine);
    }
    Ok(val as usize)
}

/// Reads chrF `beta` (exact `int` or finite exact `float`) and returns `beta ** 2`.
pub fn exact_beta_factor(obj: &Bound<'_, PyAny>) -> Found<f64> {
    if let Ok(int_obj) = obj.cast_exact::<PyInt>() {
        let val: i64 = int_obj.extract().map_err(|_| Stop::NotMine)?;
        if val.unsigned_abs() > MAX_BETA_INT {
            return Err(Stop::NotMine);
        }
        return Ok((val * val) as f64);
    }
    if let Ok(float_obj) = obj.cast_exact::<PyFloat>() {
        let val: f64 = float_obj.extract().map_err(|_| Stop::NotMine)?;
        let factor = val * val;
        if !val.is_finite() || !factor.is_finite() {
            return Err(Stop::NotMine);
        }
        return Ok(factor);
    }
    Err(Stop::NotMine)
}

/// Extracts items of an exact `list` or `tuple`.
pub fn exact_seq<'py>(obj: &Bound<'py, PyAny>) -> Found<Vec<Bound<'py, PyAny>>> {
    if let Ok(list) = obj.cast_exact::<PyList>() {
        return Ok(list.iter().collect());
    }
    if let Ok(tuple) = obj.cast_exact::<PyTuple>() {
        return Ok(tuple.iter().collect());
    }
    Err(Stop::NotMine)
}

/// Validates an exact `str` without lone surrogates and optionally lowercases non-ASCII via Python.
pub fn read_text(obj: &Bound<'_, PyAny>, lower_non_ascii: bool) -> Found<String> {
    let s = obj.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let cow = s.to_cow().map_err(|_| Stop::NotMine)?;
    if lower_non_ascii && !cow.is_ascii() {
        let lowered = s.call_method0(intern!(s.py(), "lower"))?;
        let lowered = lowered
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        return Ok(lowered.to_cow().map_err(|_| Stop::NotMine)?.into_owned());
    }
    Ok(cow.into_owned())
}

/// Reads an exact list of exact strings without lone surrogates.
pub fn read_word_list(obj: &Bound<'_, PyAny>) -> Found<Vec<String>> {
    let list = obj.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    let mut out = Vec::with_capacity(list.len());
    for item in list.iter() {
        out.push(read_text(&item, false)?);
    }
    Ok(out)
}

/// Validates `hypotheses` as an exact list/tuple of exact strings.
pub fn validate_hypotheses<'py>(obj: &Bound<'py, PyAny>) -> Found<Vec<Bound<'py, PyString>>> {
    let items = exact_seq(obj)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let s = item
            .cast_into_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        s.to_cow().map_err(|_| Stop::NotMine)?;
        out.push(s);
    }
    Ok(out)
}

/// Validates `references`, zips across streams, computes `num_refs`, and declines empty or all-None segments.
pub fn validate_references<'py>(
    obj: &Bound<'py, PyAny>,
) -> Found<(Vec<Vec<Bound<'py, PyString>>>, i64)> {
    let raw_streams = exact_seq(obj)?;
    if raw_streams.is_empty() {
        return Err(Stop::NotMine);
    }
    let mut streams = Vec::with_capacity(raw_streams.len());
    let mut min_len = usize::MAX;
    for stream in raw_streams {
        let items = exact_seq(&stream)?;
        min_len = min_len.min(items.len());
        streams.push(items);
    }
    if min_len == 0 {
        return Err(Stop::NotMine);
    }
    let mut segments = Vec::with_capacity(min_len);
    let (mut first_count, mut varies) = (None, false);
    for seg_idx in 0..min_len {
        let mut lines = Vec::with_capacity(streams.len());
        for stream in &streams {
            let Some(item) = stream.get(seg_idx) else {
                return Err(Stop::NotMine);
            };
            if item.is_none() {
                continue;
            }
            let s = item.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
            s.to_cow().map_err(|_| Stop::NotMine)?;
            lines.push(s.clone());
        }
        if lines.is_empty() {
            return Err(Stop::NotMine);
        }
        match first_count {
            None => first_count = Some(lines.len()),
            Some(prev) if prev != lines.len() => varies = true,
            Some(_) => (),
        }
        segments.push(lines);
    }
    let num_refs = if varies {
        -1
    } else {
        i64::try_from(first_count.unwrap_or(0)).map_err(|_| Stop::NotMine)?
    };
    Ok((segments, num_refs))
}

/// Counts `hyp.endswith(" .")` when `!force` and converts up to `limit` hypotheses to Rust strings.
pub fn extract_hyps(
    hyps: &[Bound<'_, PyString>],
    limit: usize,
    lower_non_ascii: bool,
    force: bool,
) -> Found<(Vec<String>, usize, usize)> {
    let count = hyps.len().min(limit);
    let (mut out, mut tok_count, mut total_bytes) = (Vec::with_capacity(count), 0usize, 0usize);
    for s in hyps.iter().take(count) {
        let cow = s.to_cow().map_err(|_| Stop::NotMine)?;
        if !force && cow.ends_with(" .") {
            tok_count += 1;
        }
        let text = if lower_non_ascii && !cow.is_ascii() {
            let lowered = s.call_method0(intern!(s.py(), "lower"))?;
            lowered
                .cast_exact::<PyString>()
                .map_err(|_| Stop::NotMine)?
                .to_cow()
                .map_err(|_| Stop::NotMine)?
                .into_owned()
        } else {
            cow.into_owned()
        };
        total_bytes = total_bytes.saturating_add(text.len());
        out.push(text);
    }
    Ok((out, tok_count, total_bytes))
}

/// Converts reference `PyString` segments to Rust strings, optionally lowercasing non-ASCII via Python.
pub fn extract_refs(
    segments: &[Vec<Bound<'_, PyString>>],
    limit: usize,
    lower_non_ascii: bool,
) -> Found<(Vec<Vec<String>>, usize)> {
    let count = segments.len().min(limit);
    let (mut out, mut total_bytes) = (Vec::with_capacity(count), 0usize);
    for seg in segments.iter().take(count) {
        let mut lines = Vec::with_capacity(seg.len());
        for s in seg {
            let text = read_text(s.as_any(), lower_non_ascii)?;
            total_bytes = total_bytes.saturating_add(text.len());
            lines.push(text);
        }
        out.push(lines);
    }
    Ok((out, total_bytes))
}

/// Calls Python's `metric._preprocess_segment` on one string and requires an exact valid `str`.
pub fn call_preprocess<'py>(
    metric: &Bound<'py, PyAny>,
    sent: &Bound<'py, PyString>,
) -> Found<(Bound<'py, PyString>, String)> {
    let res = metric.call_method1(intern!(metric.py(), "_preprocess_segment"), (sent,))?;
    let s = res
        .cast_into_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    let text = s.to_cow().map_err(|_| Stop::NotMine)?.into_owned();
    Ok((s, text))
}

/// The references of every segment.
pub type SegmentTexts = Vec<Vec<String>>;

/// Runs Python's `metric._preprocess_segment` over all reference segments (twice when `double_pass` is true).
pub fn preprocess_refs_python(
    metric: &Bound<'_, PyAny>,
    segments: &[Vec<Bound<'_, PyString>>],
    double_pass: bool,
) -> Found<(SegmentTexts, SegmentTexts, usize)> {
    let mut once_all = Vec::with_capacity(segments.len());
    let mut twice_all = Vec::with_capacity(if double_pass { segments.len() } else { 0 });
    let mut total_bytes = 0usize;
    for seg in segments {
        let (mut once_py, mut once_str) =
            (Vec::with_capacity(seg.len()), Vec::with_capacity(seg.len()));
        for s in seg {
            let (py_s, text) = call_preprocess(metric, s)?;
            total_bytes = total_bytes.saturating_add(text.len());
            once_py.push(py_s);
            once_str.push(text);
        }
        if double_pass {
            let mut twice_str = Vec::with_capacity(once_py.len());
            for py_s in &once_py {
                let (_, text) = call_preprocess(metric, py_s)?;
                total_bytes = total_bytes.saturating_add(text.len());
                twice_str.push(text);
            }
            twice_all.push(twice_str);
        }
        once_all.push(once_str);
    }
    Ok((once_all, twice_all, total_bytes))
}

/// Runs Python's `metric._preprocess_segment` over up to `limit` hypotheses and counts `tok_count`.
pub fn preprocess_hyps_python(
    metric: &Bound<'_, PyAny>,
    hyps: &[Bound<'_, PyString>],
    limit: usize,
    force: bool,
) -> Found<(Vec<String>, usize, usize)> {
    let count = hyps.len().min(limit);
    let (mut out, mut tok_count, mut total_bytes) = (Vec::with_capacity(count), 0usize, 0usize);
    for s in hyps.iter().take(count) {
        let cow = s.to_cow().map_err(|_| Stop::NotMine)?;
        if !force && cow.ends_with(" .") {
            tok_count += 1;
        }
        drop(cow);
        let (_, text) = call_preprocess(metric, s)?;
        total_bytes = total_bytes.saturating_add(text.len());
        out.push(text);
    }
    Ok((out, tok_count, total_bytes))
}
