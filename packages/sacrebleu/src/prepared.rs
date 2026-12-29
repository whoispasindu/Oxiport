//! Frozen reference cache stored behind `oxiport_sacrebleu.metrics._references.References`.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::bleu::{self, BleuRef};
use crate::chrf::{self, ChrfOpts, ChrfSegment};
use crate::input;
use crate::options::MetricOpts;
use crate::score::run_work;
use crate::stop::{Found, Watch};
use crate::ter::{self, TerSegment};
use crate::tokenize::{TerTok, TokKind};

/// Metric-specific prepared reference data and the options used to build it.
#[derive(Debug)]
pub enum PreparedData {
    Bleu {
        lowercase: bool,
        max_ngram_order: usize,
        tok: TokKind,
        refs: Vec<BleuRef>,
    },
    Chrf {
        lowercase: bool,
        whitespace: bool,
        char_order: usize,
        word_order: usize,
        refs: Vec<ChrfSegment>,
    },
    Ter {
        tok: TerTok,
        refs: Vec<TerSegment>,
    },
}

impl PreparedData {
    /// Number of reference segments stored.
    pub fn segment_count(&self) -> usize {
        match self {
            Self::Bleu { refs, .. } => refs.len(),
            Self::Chrf { refs, .. } => refs.len(),
            Self::Ter { refs, .. } => refs.len(),
        }
    }

    /// Whether this prepared cache was built with the same metric options.
    pub fn matches(&self, opts: MetricOpts) -> bool {
        match (self, opts) {
            (
                Self::Bleu {
                    lowercase,
                    max_ngram_order,
                    tok,
                    ..
                },
                MetricOpts::Bleu {
                    lowercase: lc,
                    max_ngram_order: order,
                    tok: tk,
                    ..
                },
            ) => *lowercase == lc && *max_ngram_order == order && *tok == tk,
            (
                Self::Chrf {
                    lowercase,
                    whitespace,
                    char_order,
                    word_order,
                    ..
                },
                MetricOpts::Chrf { opts: cur, .. },
            ) => {
                *lowercase == cur.lowercase
                    && *whitespace == cur.whitespace
                    && *char_order == cur.char_order
                    && *word_order == cur.word_order
            }
            (Self::Ter { tok, .. }, MetricOpts::Ter { tok: cur, .. }) => *tok == cur,
            _ => false,
        }
    }
}

/// Immutable Rust backing store for a cached reference set.
#[pyclass(frozen, module = "oxiport_sacrebleu._core")]
#[derive(Debug)]
pub struct Prepared {
    segments: Vec<Vec<String>>,
    pub(crate) data: Arc<PreparedData>,
}

impl Prepared {
    /// Wraps preprocessed reference strings and their compiled structures.
    pub fn new(segments: Vec<Vec<String>>, data: PreparedData) -> Self {
        Self {
            segments,
            data: Arc::new(data),
        }
    }
}

#[pymethods]
impl Prepared {
    /// Returns the preprocessed reference strings for each segment.
    fn segments(&self) -> Vec<Vec<String>> {
        self.segments.clone()
    }

    /// Whether the reference cache holds no segments.
    fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

/// Builds a frozen `Prepared` cache for the active metric.
pub fn build_prepared(
    metric: &Bound<'_, PyAny>,
    opts: MetricOpts,
    py_refs: &[Vec<Bound<'_, PyString>>],
) -> Found<Prepared> {
    match opts {
        MetricOpts::Bleu {
            lowercase,
            max_ngram_order,
            tok,
            ..
        } => prepare_bleu(metric, py_refs, lowercase, max_ngram_order, tok),
        MetricOpts::Chrf { opts, .. } => prepare_chrf(metric.py(), py_refs, opts),
        MetricOpts::Ter { tok, .. } => prepare_ter(metric, py_refs, tok),
    }
}

fn prepare_bleu(
    metric: &Bound<'_, PyAny>,
    py_refs: &[Vec<Bound<'_, PyString>>],
    lowercase: bool,
    max_ngram_order: usize,
    tok: TokKind,
) -> Found<Prepared> {
    let py = metric.py();
    let (raw, bytes, pre) = if tok == TokKind::Python {
        let (once, _, bytes) = input::preprocess_refs_python(metric, py_refs, false)?;
        (once, bytes, true)
    } else {
        let (raw, bytes) = input::extract_refs(py_refs, py_refs.len(), lowercase)?;
        (raw, bytes, false)
    };
    let (segments, built) = run_work(py, bytes >= 2048 || raw.len() >= 8, || {
        let mut watch = Watch::default();
        bleu::prepare_refs(&raw, lowercase, tok, max_ngram_order, pre, &mut watch)
    })?;
    Ok(Prepared::new(
        segments,
        PreparedData::Bleu {
            lowercase,
            max_ngram_order,
            tok,
            refs: built,
        },
    ))
}

fn prepare_chrf(
    py: Python<'_>,
    py_refs: &[Vec<Bound<'_, PyString>>],
    opts: ChrfOpts,
) -> Found<Prepared> {
    let (raw, bytes) = input::extract_refs(py_refs, py_refs.len(), opts.lowercase)?;
    let (segments, built) = run_work(py, bytes >= 2048 || raw.len() >= 8, || {
        let mut watch = Watch::default();
        chrf::prepare_refs(&raw, opts, &mut watch)
    })?;
    Ok(Prepared::new(
        segments,
        PreparedData::Chrf {
            lowercase: opts.lowercase,
            whitespace: opts.whitespace,
            char_order: opts.char_order,
            word_order: opts.word_order,
            refs: built,
        },
    ))
}

fn prepare_ter(
    metric: &Bound<'_, PyAny>,
    py_refs: &[Vec<Bound<'_, PyString>>],
    tok: TerTok,
) -> Found<Prepared> {
    let py = metric.py();
    match tok.rust_opts() {
        Some(tok_opts) => {
            let (raw, bytes) =
                input::extract_refs(py_refs, py_refs.len(), !tok_opts.case_sensitive)?;
            let (segments, built) = run_work(py, bytes >= 2048 || raw.len() >= 8, || {
                let mut watch = Watch::default();
                ter::prepare_refs_rust(&raw, tok_opts, &mut watch)
            })?;
            Ok(Prepared::new(
                segments,
                PreparedData::Ter { tok, refs: built },
            ))
        }
        None => {
            let (once, twice, _) = input::preprocess_refs_python(metric, py_refs, true)?;
            let built = ter::prepare_refs_pretokenized(&twice);
            Ok(Prepared::new(once, PreparedData::Ter { tok, refs: built }))
        }
    }
}
