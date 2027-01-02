//! Exact class checks, metric options, and cache validation.

use std::sync::Arc;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet};

use crate::chrf::ChrfOpts;
use crate::input::{check_no_shadow, exact_beta_factor, exact_bool, exact_usize};
use crate::prepared::{Prepared, PreparedData};
use crate::stop::{Found, Stop};
use crate::tokenize::{TerTok, TerTokOpts, TokKind};

const MAX_ORDER: usize = 32;

const BLEU_SHADOW: &[&str] = &[
    "_extract_corpus_statistics",
    "_cache_references",
    "_preprocess_segment",
    "_extract_reference_info",
    "_compute_segment_statistics",
    "_get_closest_ref_len",
];

const CHRF_SHADOW: &[&str] = &[
    "_extract_corpus_statistics",
    "_cache_references",
    "_preprocess_segment",
    "_extract_reference_info",
    "_compute_segment_statistics",
    "_get_match_statistics",
    "_remove_punctuation",
    "_compute_f_score",
    "_PUNCTS",
];

const TER_SHADOW: &[&str] = &[
    "_extract_corpus_statistics",
    "_cache_references",
    "_preprocess_segment",
    "_extract_reference_info",
    "_compute_segment_statistics",
];

/// Validated runtime options read from a `BLEU`, `CHRF`, or `TER` instance.
#[derive(Debug, Clone, Copy)]
pub enum MetricOpts {
    Bleu {
        lowercase: bool,
        force: bool,
        max_ngram_order: usize,
        tok: TokKind,
    },
    Chrf {
        force: bool,
        opts: ChrfOpts,
    },
    Ter {
        force: bool,
        tok: TerTok,
    },
}

/// Original Python classes and constants kept for exact identity checks.
#[derive(Debug)]
pub struct Classes {
    pub bleu: Py<PyAny>,
    pub chrf: Py<PyAny>,
    pub ter: Py<PyAny>,
    pub references: Py<PyAny>,
    pub tok_13a: Py<PyAny>,
    pub tok_re: Py<PyAny>,
    pub tok_none: Py<PyAny>,
    pub tok_char: Py<PyAny>,
    pub tok_tercom: Py<PyAny>,
    tok_rules: Py<PyAny>,
    chrf_puncts: Py<PyAny>,
    chrf_puncts_copy: Py<PySet>,
}

impl Classes {
    /// Captures the original classes and `CHRF._PUNCTS` snapshot at startup.
    pub fn new(py: Python<'_>, parts: &Bound<'_, PyDict>) -> PyResult<Self> {
        let get = |name: &str| -> PyResult<Bound<'_, PyAny>> {
            parts.get_item(name)?.ok_or_else(|| {
                pyo3::exceptions::PyKeyError::new_err(format!("missing startup object: {name}"))
            })
        };
        let chrf = get("CHRF")?;
        let puncts = chrf.getattr("_PUNCTS")?;
        let tok_re = get("TokenizerRegexp")?;
        let copy = PySet::empty(py)?;
        for item in puncts.try_iter()? {
            copy.add(item?)?;
        }
        Ok(Self {
            bleu: get("BLEU")?.unbind(),
            chrf: chrf.unbind(),
            ter: get("TER")?.unbind(),
            references: get("References")?.unbind(),
            tok_13a: get("Tokenizer13a")?.unbind(),
            tok_rules: tok_re.call0()?.getattr("_re")?.unbind(),
            tok_re: tok_re.unbind(),
            tok_none: get("NoneTokenizer")?.unbind(),
            tok_char: get("TokenizerChar")?.unbind(),
            tok_tercom: get("TercomTokenizer")?.unbind(),
            chrf_puncts: puncts.unbind(),
            chrf_puncts_copy: copy.unbind(),
        })
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for obj in [
            &self.bleu,
            &self.chrf,
            &self.ter,
            &self.references,
            &self.tok_13a,
            &self.tok_re,
            &self.tok_none,
            &self.tok_char,
            &self.tok_tercom,
            &self.tok_rules,
            &self.chrf_puncts,
        ] {
            visit.call(obj)?;
        }
        visit.call(&self.chrf_puncts_copy)
    }

    /// Reads and validates options from an exact `BLEU`, `CHRF`, or `TER` instance.
    pub fn read_metric(&self, me: &Bound<'_, PyAny>) -> Found<MetricOpts> {
        let kind = me.get_type();
        if kind.is(&self.bleu) {
            return self.read_bleu(me);
        }
        if kind.is(&self.chrf) {
            return self.read_chrf(me);
        }
        if kind.is(&self.ter) {
            return self.read_ter(me);
        }
        Err(Stop::NotMine)
    }

    fn read_bleu(&self, me: &Bound<'_, PyAny>) -> Found<MetricOpts> {
        let py = me.py();
        check_no_shadow(me, BLEU_SHADOW)?;
        let lowercase = exact_bool(&me.getattr(intern!(py, "lowercase"))?)?;
        let force = exact_bool(&me.getattr(intern!(py, "_force"))?)?;
        let max_ngram_order = exact_usize(&me.getattr(intern!(py, "max_ngram_order"))?, MAX_ORDER)?;
        let tokenizer = me.getattr(intern!(py, "tokenizer"))?;
        let tok = self.classify_bleu_tokenizer(&tokenizer)?;
        Ok(MetricOpts::Bleu {
            lowercase,
            force,
            max_ngram_order,
            tok,
        })
    }

    fn classify_bleu_tokenizer(&self, tok: &Bound<'_, PyAny>) -> Found<TokKind> {
        let kind = tok.get_type();
        if kind.is(&self.tok_13a) {
            self.check_tok_13a(tok)?;
            return Ok(TokKind::T13a);
        }
        if kind.is(&self.tok_re) {
            self.check_tok_re(tok)?;
            return Ok(TokKind::Re);
        }
        if kind.is(&self.tok_none) {
            check_no_shadow(tok, &["__call__"])?;
            return Ok(TokKind::None);
        }
        if kind.is(&self.tok_char) {
            check_no_shadow(tok, &["__call__"])?;
            return Ok(TokKind::Char);
        }
        Ok(TokKind::Python)
    }

    fn read_chrf(&self, me: &Bound<'_, PyAny>) -> Found<MetricOpts> {
        let py = me.py();
        check_no_shadow(me, CHRF_SHADOW)?;
        let puncts = self.chrf.bind(py).getattr(intern!(py, "_PUNCTS"))?;
        if !puncts.is(&self.chrf_puncts) || !puncts.eq(&self.chrf_puncts_copy)? {
            return Err(Stop::NotMine);
        }
        let char_order = exact_usize(&me.getattr(intern!(py, "char_order"))?, MAX_ORDER)?;
        let word_order = exact_usize(&me.getattr(intern!(py, "word_order"))?, MAX_ORDER)?;
        let order = exact_usize(&me.getattr(intern!(py, "order"))?, MAX_ORDER * 2)?;
        if order == 0 || order != char_order + word_order {
            return Err(Stop::NotMine);
        }
        let factor = exact_beta_factor(&me.getattr(intern!(py, "beta"))?)?;
        let lowercase = exact_bool(&me.getattr(intern!(py, "lowercase"))?)?;
        let whitespace = exact_bool(&me.getattr(intern!(py, "whitespace"))?)?;
        let eps_smoothing = exact_bool(&me.getattr(intern!(py, "eps_smoothing"))?)?;
        let force = exact_bool(&me.getattr(intern!(py, "_force"))?)?;
        let opts = ChrfOpts {
            char_order,
            word_order,
            factor,
            lowercase,
            whitespace,
            eps_smoothing,
        };
        Ok(MetricOpts::Chrf { force, opts })
    }

    fn read_ter(&self, me: &Bound<'_, PyAny>) -> Found<MetricOpts> {
        let py = me.py();
        check_no_shadow(me, TER_SHADOW)?;
        let force = exact_bool(&me.getattr(intern!(py, "_force"))?)?;
        let tokenizer = me.getattr(intern!(py, "tokenizer"))?;
        let tok = if tokenizer.get_type().is(&self.tok_tercom) {
            self.read_tercom_opts(&tokenizer)?
        } else {
            TerTok::Custom
        };
        Ok(MetricOpts::Ter { force, tok })
    }

    /// Validates an exact `Tokenizer13a` instance.
    pub fn check_tok_13a(&self, tok: &Bound<'_, PyAny>) -> Found<()> {
        if !tok.get_type().is(&self.tok_13a) {
            return Err(Stop::NotMine);
        }
        check_no_shadow(tok, &["__call__"])?;
        let post = tok
            .getattr(intern!(tok.py(), "_post_tokenizer"))
            .map_err(|_| Stop::NotMine)?;
        self.check_tok_re(&post)
    }

    /// Validates an exact `TokenizerRegexp` instance.
    pub fn check_tok_re(&self, tok: &Bound<'_, PyAny>) -> Found<()> {
        if !tok.get_type().is(&self.tok_re) {
            return Err(Stop::NotMine);
        }
        check_no_shadow(tok, &["__call__"])?;
        let rules = tok
            .getattr(intern!(tok.py(), "_re"))
            .map_err(|_| Stop::NotMine)?;
        let rules = rules.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
        if rules.eq(&self.tok_rules)? {
            Ok(())
        } else {
            Err(Stop::NotMine)
        }
    }

    /// Validates an exact `TokenizerChar` instance.
    pub fn check_tok_char(&self, tok: &Bound<'_, PyAny>) -> Found<()> {
        if !tok.get_type().is(&self.tok_char) {
            return Err(Stop::NotMine);
        }
        check_no_shadow(tok, &["__call__"])
    }

    /// Reads options from an exact `TercomTokenizer`.
    pub fn read_tercom_opts(&self, tok: &Bound<'_, PyAny>) -> Found<TerTok> {
        if !tok.get_type().is(&self.tok_tercom) {
            return Err(Stop::NotMine);
        }
        check_no_shadow(tok, &["__call__", "ASIAN_PUNCT", "FULL_WIDTH_PUNCT"])?;
        let py = tok.py();
        let opts = TerTokOpts {
            normalized: exact_bool(&tok.getattr(intern!(py, "_normalized"))?)?,
            no_punct: exact_bool(&tok.getattr(intern!(py, "_no_punct"))?)?,
            case_sensitive: exact_bool(&tok.getattr(intern!(py, "_case_sensitive"))?)?,
        };
        if exact_bool(&tok.getattr(intern!(py, "_asian_support"))?)? {
            Ok(TerTok::Asian(opts))
        } else {
            Ok(TerTok::Rust(opts))
        }
    }

    /// Validates and returns the cached `PreparedData` on `me._ref_cache`.
    pub fn read_cache(&self, me: &Bound<'_, PyAny>, opts: MetricOpts) -> Found<Arc<PreparedData>> {
        let py = me.py();
        let cache = me.getattr(intern!(py, "_ref_cache"))?;
        if !cache.get_type().is(&self.references)
            || !cache.getattr(intern!(py, "_items"))?.is_none()
        {
            return Err(Stop::NotMine);
        }
        let prepared_obj = cache.getattr(intern!(py, "_prepared"))?;
        let prepared = prepared_obj
            .cast_exact::<Prepared>()
            .map_err(|_| Stop::NotMine)?;
        if !prepared.get().data.matches(opts) {
            return Err(Stop::NotMine);
        }
        if matches!(opts, MetricOpts::Bleu { .. } | MetricOpts::Ter { .. }) {
            let saved_tok = cache.getattr(intern!(py, "_tokenizer"))?;
            let live_tok = me.getattr(intern!(py, "tokenizer"))?;
            if !saved_tok.is(&live_tok) {
                return Err(Stop::NotMine);
            }
        }
        Ok(Arc::clone(&prepared.get().data))
    }
}
