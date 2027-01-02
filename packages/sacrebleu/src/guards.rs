//! Per-metric and per-tokenizer guards watching replaced Python bindings.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::guard::Guard;
use crate::options::{Classes, MetricOpts};
use crate::stop::Found;
use crate::tokenize::TokKind;

const METRIC_METHODS: &[&str] = &["_extract_corpus_statistics", "_cache_references"];

const LIB_TER_NAMES: &[&str] = &[
    "math",
    "translation_edit_rate",
    "_shift",
    "_perform_shift",
    "_find_shifted_pairs",
    "_flip_trace",
    "trace_to_alignment",
    "BeamEditDistance",
    "_COST_INS",
    "_COST_DEL",
    "_COST_SUB",
    "_MAX_SHIFT_SIZE",
    "_MAX_SHIFT_DIST",
    "_BEAM_WIDTH",
    "_MAX_CACHE_SIZE",
    "_MAX_SHIFT_CANDIDATES",
    "_INT_INFINITY",
    "_OP_INS",
    "_OP_DEL",
    "_OP_NOP",
    "_OP_SUB",
    "_OP_UNDEF",
    "_FLIP_OPS",
];

const BEAM_METHODS: &[&str] = &[
    "__init__",
    "__call__",
    "_edit_distance",
    "_add_cache",
    "_find_cache",
];

/// Guards for each metric, `lib_ter`, and each Rust-accelerated tokenizer.
#[derive(Debug)]
pub struct Guards {
    pub bleu: Guard,
    pub chrf: Guard,
    pub ter: Guard,
    pub lib_ter: Guard,
    pub tok_13a: Guard,
    pub tok_re: Guard,
    pub tok_none: Guard,
    pub tok_char: Guard,
    pub tok_tercom: Guard,
}

fn fetch<'py>(parts: &Bound<'py, PyDict>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    parts.get_item(name)?.ok_or_else(|| {
        pyo3::exceptions::PyKeyError::new_err(format!("missing startup module: {name}"))
    })
}

fn bleu_guard(
    same: &Bound<'_, PyAny>,
    parts: &Bound<'_, PyDict>,
    cls: &Classes,
) -> PyResult<Guard> {
    let py = same.py();
    Guard::new(
        same,
        &[
            (fetch(parts, "Metric")?, METRIC_METHODS),
            (
                fetch(parts, "mod_bleu")?,
                &["BLEU", "extract_all_word_ngrams"],
            ),
            (
                cls.bleu.bind(py).clone(),
                &[
                    "_preprocess_segment",
                    "_extract_reference_info",
                    "_compute_segment_statistics",
                    "_get_closest_ref_len",
                ],
            ),
            (fetch(parts, "mod_helpers")?, &["extract_all_word_ngrams"]),
        ],
    )
}

fn chrf_guard(
    same: &Bound<'_, PyAny>,
    parts: &Bound<'_, PyDict>,
    cls: &Classes,
) -> PyResult<Guard> {
    let py = same.py();
    Guard::new(
        same,
        &[
            (fetch(parts, "Metric")?, METRIC_METHODS),
            (
                fetch(parts, "mod_chrf")?,
                &[
                    "CHRF",
                    "extract_all_char_ngrams",
                    "extract_word_ngrams",
                    "Counter",
                ],
            ),
            (
                cls.chrf.bind(py).clone(),
                &[
                    "_preprocess_segment",
                    "_extract_reference_info",
                    "_compute_segment_statistics",
                    "_get_match_statistics",
                    "_remove_punctuation",
                    "_compute_f_score",
                    "_PUNCTS",
                ],
            ),
            (
                fetch(parts, "mod_helpers")?,
                &["extract_all_char_ngrams", "extract_word_ngrams", "Counter"],
            ),
        ],
    )
}

fn ter_guards(
    same: &Bound<'_, PyAny>,
    parts: &Bound<'_, PyDict>,
    cls: &Classes,
) -> PyResult<(Guard, Guard)> {
    let py = same.py();
    let m_lib_ter = fetch(parts, "mod_lib_ter")?;
    let beam = m_lib_ter.getattr("BeamEditDistance")?;
    let lib_ter = Guard::new(same, &[(m_lib_ter, LIB_TER_NAMES), (beam, BEAM_METHODS)])?;
    let ter = Guard::new(
        same,
        &[
            (fetch(parts, "Metric")?, METRIC_METHODS),
            (fetch(parts, "mod_ter")?, &["TER", "translation_edit_rate"]),
            (
                cls.ter.bind(py).clone(),
                &[
                    "_preprocess_segment",
                    "_extract_reference_info",
                    "_compute_segment_statistics",
                ],
            ),
        ],
    )?;
    Ok((ter, lib_ter))
}

fn simple_tok_guard(
    same: &Bound<'_, PyAny>,
    parts: &Bound<'_, PyDict>,
    mod_key: &str,
    mod_names: &[&str],
    cls: &Py<PyAny>,
) -> PyResult<Guard> {
    Guard::new(
        same,
        &[
            (fetch(parts, mod_key)?, mod_names),
            (cls.bind(same.py()).clone(), &["__call__"]),
        ],
    )
}

fn tercom_guard(
    same: &Bound<'_, PyAny>,
    parts: &Bound<'_, PyDict>,
    cls: &Classes,
) -> PyResult<Guard> {
    Guard::new(
        same,
        &[
            (
                fetch(parts, "mod_tercom")?,
                &[
                    "re",
                    "TercomTokenizer",
                    "_normalize_general_and_western",
                    "_normalize_asian",
                    "_remove_punct",
                    "_remove_asian_punct",
                ],
            ),
            (
                cls.tok_tercom.bind(same.py()).clone(),
                &["__call__", "ASIAN_PUNCT", "FULL_WIDTH_PUNCT"],
            ),
        ],
    )
}

impl Guards {
    /// Captures all watched modules and classes at package startup.
    pub fn new(
        same: &Bound<'_, PyAny>,
        parts: &Bound<'_, PyDict>,
        cls: &Classes,
    ) -> PyResult<Self> {
        let py = same.py();
        let (ter, lib_ter) = ter_guards(same, parts, cls)?;
        let tok_13a = Guard::new(
            same,
            &[
                (
                    fetch(parts, "mod_13a")?,
                    &["Tokenizer13a", "TokenizerRegexp"],
                ),
                (cls.tok_13a.bind(py).clone(), &["__call__"]),
                (cls.tok_re.bind(py).clone(), &["__call__"]),
            ],
        )?;
        Ok(Self {
            bleu: bleu_guard(same, parts, cls)?,
            chrf: chrf_guard(same, parts, cls)?,
            ter,
            lib_ter,
            tok_13a,
            tok_re: simple_tok_guard(
                same,
                parts,
                "mod_re",
                &["TokenizerRegexp", "re"],
                &cls.tok_re,
            )?,
            tok_none: simple_tok_guard(same, parts, "mod_none", &["NoneTokenizer"], &cls.tok_none)?,
            tok_char: simple_tok_guard(same, parts, "mod_char", &["TokenizerChar"], &cls.tok_char)?,
            tok_tercom: tercom_guard(same, parts, cls)?,
        })
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for guard in [
            &self.bleu,
            &self.chrf,
            &self.ter,
            &self.lib_ter,
            &self.tok_13a,
            &self.tok_re,
            &self.tok_none,
            &self.tok_char,
            &self.tok_tercom,
        ] {
            guard.traverse(visit)?;
        }
        Ok(())
    }

    /// Checks only the guards required for the active metric and tokenizer.
    pub fn check_metric(&self, py: Python<'_>, opts: MetricOpts) -> Found<()> {
        match opts {
            MetricOpts::Bleu { tok, .. } => {
                self.bleu.check(py)?;
                match tok {
                    TokKind::T13a => self.tok_13a.check(py),
                    TokKind::Re => self.tok_re.check(py),
                    TokKind::None => self.tok_none.check(py),
                    TokKind::Char => self.tok_char.check(py),
                    TokKind::Python => Ok(()),
                }
            }
            MetricOpts::Chrf { .. } => self.chrf.check(py),
            MetricOpts::Ter { tok, .. } => {
                self.ter.check(py)?;
                self.lib_ter.check(py)?;
                if tok.rust_opts().is_some() {
                    self.tok_tercom.check(py)?;
                }
                Ok(())
            }
        }
    }
}
