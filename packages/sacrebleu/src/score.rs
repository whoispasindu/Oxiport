//! Dispatch between Rust scoring and Python inputs for BLEU, chrF, and TER.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyList, PyString};

use crate::bleu;
use crate::chrf::{self, ChrfOpts};
use crate::input;
use crate::options::MetricOpts;
use crate::prepared::PreparedData;
use crate::stop::{Found, Stop, Watch};
use crate::ter;
use crate::tokenize::{TerTok, TokKind};

/// Releases the GIL when the work is large enough to justify detaching.
pub fn run_work<T: Send>(py: Python<'_>, detach: bool, work: impl FnOnce() -> T + Send) -> T {
    if detach { py.detach(work) } else { work() }
}

fn to_py_int_matrix<'py>(py: Python<'py>, rows: Vec<Vec<usize>>) -> PyResult<Bound<'py, PyList>> {
    let out = PyList::empty(py);
    for row in rows {
        out.append(PyList::new(py, row)?)?;
    }
    Ok(out)
}

fn to_py_ter_matrix<'py>(py: Python<'py>, rows: Vec<(i64, f64)>) -> PyResult<Bound<'py, PyList>> {
    let out = PyList::empty(py);
    for (edits, avg_len) in rows {
        let pair = PyList::empty(py);
        pair.append(edits)?;
        pair.append(avg_len)?;
        out.append(pair)?;
    }
    Ok(out)
}

/// Scores hypotheses against a cached `PreparedData`.
pub fn score_cached<'py>(
    metric: &Bound<'py, PyAny>,
    opts: MetricOpts,
    py_hyps: &[Bound<'py, PyString>],
    cached: Arc<PreparedData>,
) -> Found<(Bound<'py, PyList>, usize)> {
    let limit = cached.segment_count();
    match opts {
        MetricOpts::Bleu {
            lowercase,
            force,
            max_ngram_order,
            tok,
        } => score_bleu_cached(
            metric,
            py_hyps,
            cached,
            (lowercase, force, max_ngram_order, tok),
        ),
        MetricOpts::Chrf { force, opts } => {
            score_chrf_cached(metric.py(), py_hyps, limit, force, opts, cached)
        }
        MetricOpts::Ter { force, tok } => {
            score_ter_cached(metric, py_hyps, limit, force, tok, cached)
        }
    }
}

fn score_bleu_cached<'py>(
    metric: &Bound<'py, PyAny>,
    py_hyps: &[Bound<'py, PyString>],
    cached: Arc<PreparedData>,
    cfg: (bool, bool, usize, TokKind),
) -> Found<(Bound<'py, PyList>, usize)> {
    let (lowercase, force, max_order, tok) = cfg;
    let py = metric.py();
    let (hyps, tok_count, bytes, pre) = read_bleu_hyps(
        metric,
        py_hyps,
        cached.segment_count(),
        lowercase,
        force,
        tok,
    )?;
    let rows = run_work(py, bytes >= 2048 || hyps.len() >= 8, || {
        let mut watch = Watch::default();
        match cached.as_ref() {
            PreparedData::Bleu { refs, .. } => {
                bleu::score_with_prepared(&hyps, refs, lowercase, tok, max_order, pre, &mut watch)
            }
            _ => Err(Stop::NotMine),
        }
    })?;
    Ok((to_py_int_matrix(py, rows)?, tok_count))
}

fn score_chrf_cached<'py>(
    py: Python<'py>,
    py_hyps: &[Bound<'py, PyString>],
    limit: usize,
    force: bool,
    opts: ChrfOpts,
    cached: Arc<PreparedData>,
) -> Found<(Bound<'py, PyList>, usize)> {
    let (hyps, tok_count, bytes) = input::extract_hyps(py_hyps, limit, opts.lowercase, force)?;
    let rows = run_work(py, bytes >= 2048 || hyps.len() >= 8, || {
        let mut watch = Watch::default();
        match cached.as_ref() {
            PreparedData::Chrf { refs, .. } => {
                chrf::score_with_prepared(&hyps, refs, opts, &mut watch)
            }
            _ => Err(Stop::NotMine),
        }
    })?;
    Ok((to_py_int_matrix(py, rows)?, tok_count))
}

fn score_ter_cached<'py>(
    metric: &Bound<'py, PyAny>,
    py_hyps: &[Bound<'py, PyString>],
    limit: usize,
    force: bool,
    tok: TerTok,
    cached: Arc<PreparedData>,
) -> Found<(Bound<'py, PyList>, usize)> {
    let py = metric.py();
    let rust_opts = tok.rust_opts();
    let (hyps, tok_count, bytes) = read_ter_hyps(metric, py_hyps, limit, force, tok)?;
    let rows = run_work(py, bytes >= 64 || hyps.len() >= 2, || {
        let mut watch = Watch::default();
        match cached.as_ref() {
            PreparedData::Ter { refs, .. } => {
                ter::score_with_prepared(&hyps, refs, rust_opts, &mut watch)
            }
            _ => Err(Stop::NotMine),
        }
    })?;
    Ok((to_py_ter_matrix(py, rows)?, tok_count))
}

/// Scores hypotheses directly against uncached references.
pub fn score_uncached<'py>(
    metric: &Bound<'py, PyAny>,
    opts: MetricOpts,
    py_hyps: &[Bound<'py, PyString>],
    py_refs: &[Vec<Bound<'py, PyString>>],
) -> Found<(Bound<'py, PyList>, usize)> {
    let limit = py_hyps.len().min(py_refs.len());
    match opts {
        MetricOpts::Bleu {
            lowercase,
            force,
            max_ngram_order,
            tok,
        } => score_bleu_direct(
            metric,
            py_hyps,
            py_refs,
            limit,
            (lowercase, force, max_ngram_order, tok),
        ),
        MetricOpts::Chrf { force, opts } => {
            score_chrf_direct(metric.py(), py_hyps, py_refs, limit, force, opts)
        }
        MetricOpts::Ter { force, tok } => {
            score_ter_direct(metric, py_hyps, py_refs, limit, force, tok)
        }
    }
}

fn score_bleu_direct<'py>(
    metric: &Bound<'py, PyAny>,
    py_hyps: &[Bound<'py, PyString>],
    py_refs: &[Vec<Bound<'py, PyString>>],
    limit: usize,
    cfg: (bool, bool, usize, TokKind),
) -> Found<(Bound<'py, PyList>, usize)> {
    let (lowercase, force, max_order, tok) = cfg;
    let py = metric.py();
    let (refs, rb, pre) = if tok == TokKind::Python {
        let (r, _, rb) = input::preprocess_refs_python(metric, py_refs, false)?;
        (r, rb, true)
    } else {
        let (r, rb) = input::extract_refs(py_refs, limit, lowercase)?;
        (r, rb, false)
    };
    let (hyps, tok_count, hb, _) = read_bleu_hyps(metric, py_hyps, limit, lowercase, force, tok)?;
    let rows = run_work(py, rb.saturating_add(hb) >= 2048 || limit >= 8, || {
        let mut watch = Watch::default();
        bleu::score_direct(&hyps, &refs, lowercase, tok, max_order, pre, &mut watch)
    })?;
    Ok((to_py_int_matrix(py, rows)?, tok_count))
}

fn score_chrf_direct<'py>(
    py: Python<'py>,
    py_hyps: &[Bound<'py, PyString>],
    py_refs: &[Vec<Bound<'py, PyString>>],
    limit: usize,
    force: bool,
    opts: ChrfOpts,
) -> Found<(Bound<'py, PyList>, usize)> {
    let (refs, rb) = input::extract_refs(py_refs, limit, opts.lowercase)?;
    let (hyps, tok_count, hb) = input::extract_hyps(py_hyps, limit, opts.lowercase, force)?;
    let rows = run_work(py, rb.saturating_add(hb) >= 2048 || limit >= 8, || {
        let mut watch = Watch::default();
        chrf::score_direct(&hyps, &refs, opts, &mut watch)
    })?;
    Ok((to_py_int_matrix(py, rows)?, tok_count))
}

fn score_ter_direct<'py>(
    metric: &Bound<'py, PyAny>,
    py_hyps: &[Bound<'py, PyString>],
    py_refs: &[Vec<Bound<'py, PyString>>],
    limit: usize,
    force: bool,
    tok: TerTok,
) -> Found<(Bound<'py, PyList>, usize)> {
    let py = metric.py();
    let rust_opts = tok.rust_opts();
    let (refs, rb) = match rust_opts {
        Some(t) => input::extract_refs(py_refs, limit, !t.case_sensitive)?,
        None => {
            let (_, r, rb) = input::preprocess_refs_python(metric, py_refs, true)?;
            (r, rb)
        }
    };
    let (hyps, tok_count, hb) = read_ter_hyps(metric, py_hyps, limit, force, tok)?;
    let rows = run_work(py, rb.saturating_add(hb) >= 64 || limit >= 2, || {
        let mut watch = Watch::default();
        ter::score_direct(&hyps, &refs, rust_opts, &mut watch)
    })?;
    Ok((to_py_ter_matrix(py, rows)?, tok_count))
}

fn read_bleu_hyps(
    metric: &Bound<'_, PyAny>,
    py_hyps: &[Bound<'_, PyString>],
    limit: usize,
    lowercase: bool,
    force: bool,
    tok: TokKind,
) -> Found<(Vec<String>, usize, usize, bool)> {
    if tok == TokKind::Python {
        let (h, tc, b) = input::preprocess_hyps_python(metric, py_hyps, limit, force)?;
        Ok((h, tc, b, true))
    } else {
        let (h, tc, b) = input::extract_hyps(py_hyps, limit, lowercase, force)?;
        Ok((h, tc, b, false))
    }
}

fn read_ter_hyps(
    metric: &Bound<'_, PyAny>,
    py_hyps: &[Bound<'_, PyString>],
    limit: usize,
    force: bool,
    tok: TerTok,
) -> Found<(Vec<String>, usize, usize)> {
    match tok.rust_opts() {
        Some(t) => input::extract_hyps(py_hyps, limit, !t.case_sensitive, force),
        None => input::preprocess_hyps_python(metric, py_hyps, limit, force),
    }
}
