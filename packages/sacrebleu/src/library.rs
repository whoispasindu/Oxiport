//! The Python entry points exposed by `oxiport_sacrebleu._core`.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use crate::guards::Guards;
use crate::input;
use crate::options::{Classes, MetricOpts};
use crate::prepared::build_prepared;
use crate::score::{run_work, score_cached, score_uncached};
use crate::stop::{Found, Stop, Watch, finish};
use crate::ter;
use crate::tokenize;

#[derive(Debug)]
struct Core {
    guards: Guards,
    classes: Classes,
}

/// The compiled fast paths and their saved original Python bindings.
#[pyclass(module = "oxiport_sacrebleu._core")]
#[derive(Debug)]
pub struct Library(Option<Core>);

#[pymethods]
impl Library {
    #[new]
    fn new(same: &Bound<'_, PyAny>, parts: &Bound<'_, PyDict>) -> PyResult<Self> {
        let py = same.py();
        let classes = Classes::new(py, parts)?;
        let guards = Guards::new(same, parts, &classes)?;
        Ok(Self(Some(Core { guards, classes })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.guards.traverse(&visit)?;
            core.classes.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Computes corpus segment statistics and the tokenized-period warning count.
    fn statistics<'py>(
        &self,
        metric: &Bound<'py, PyAny>,
        hypotheses: &Bound<'py, PyAny>,
        references: &Bound<'py, PyAny>,
    ) -> PyResult<Option<(Bound<'py, PyList>, usize)>> {
        finish(
            self.core()
                .and_then(|core| core.statistics(metric, hypotheses, references)),
        )
    }

    /// Builds a lazy `References` cache and computes `num_refs`.
    fn references<'py>(
        &self,
        metric: &Bound<'py, PyAny>,
        references: &Bound<'py, PyAny>,
    ) -> PyResult<Option<(Bound<'py, PyAny>, i64)>> {
        finish(
            self.core()
                .and_then(|core| core.references(metric, references)),
        )
    }

    /// Direct fast path for `lib_ter.translation_edit_rate`.
    fn ter(
        &self,
        words_hyp: &Bound<'_, PyAny>,
        words_ref: &Bound<'_, PyAny>,
    ) -> PyResult<Option<(i64, usize)>> {
        finish(self.core().and_then(|core| core.ter(words_hyp, words_ref)))
    }

    /// Direct fast path for `Tokenizer13a.__call__`.
    fn tokenize_13a(
        &self,
        tok: &Bound<'_, PyAny>,
        line: &Bound<'_, PyAny>,
    ) -> PyResult<Option<String>> {
        finish(self.core().and_then(|core| {
            core.guards.tok_13a.check(tok.py())?;
            core.classes.check_tok_13a(tok)?;
            let text = input::read_text(line, false)?;
            Ok(run_work(tok.py(), text.len() >= 4096, || {
                tokenize::tokenize_13a(&text)
            }))
        }))
    }

    /// Direct fast path for `TokenizerRegexp.__call__`.
    fn tokenize_re(
        &self,
        tok: &Bound<'_, PyAny>,
        line: &Bound<'_, PyAny>,
    ) -> PyResult<Option<String>> {
        finish(self.core().and_then(|core| {
            core.guards.tok_re.check(tok.py())?;
            core.classes.check_tok_re(tok)?;
            let text = input::read_text(line, false)?;
            Ok(run_work(tok.py(), text.len() >= 4096, || {
                tokenize::tokenize_re(&text)
            }))
        }))
    }

    /// Direct fast path for `TokenizerChar.__call__`.
    fn tokenize_char(
        &self,
        tok: &Bound<'_, PyAny>,
        line: &Bound<'_, PyAny>,
    ) -> PyResult<Option<String>> {
        finish(self.core().and_then(|core| {
            core.guards.tok_char.check(tok.py())?;
            core.classes.check_tok_char(tok)?;
            let text = input::read_text(line, false)?;
            Ok(run_work(tok.py(), text.len() >= 4096, || {
                tokenize::tokenize_char(&text)
            }))
        }))
    }

    /// Direct fast path for `TercomTokenizer.__call__`.
    fn tokenize_tercom(
        &self,
        tok: &Bound<'_, PyAny>,
        line: &Bound<'_, PyAny>,
    ) -> PyResult<Option<String>> {
        finish(self.core().and_then(|core| {
            core.guards.tok_tercom.check(tok.py())?;
            let opts = core
                .classes
                .read_tercom_opts(tok)?
                .rust_opts()
                .ok_or(Stop::NotMine)?;
            let text = input::read_text(line, !opts.case_sensitive)?;
            Ok(run_work(tok.py(), text.len() >= 4096, || {
                tokenize::tokenize_tercom(&text, opts)
            }))
        }))
    }
}

impl Library {
    fn core(&self) -> Found<&Core> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl Core {
    fn ter(
        &self,
        words_hyp: &Bound<'_, PyAny>,
        words_ref: &Bound<'_, PyAny>,
    ) -> Found<(i64, usize)> {
        let py = words_hyp.py();
        self.guards.lib_ter.check(py)?;
        let hyp = input::read_word_list(words_hyp)?;
        let refs = input::read_word_list(words_ref)?;
        run_work(py, hyp.len() >= 8 && refs.len() >= 8, || {
            let h: Vec<&str> = hyp.iter().map(String::as_str).collect();
            let r: Vec<&str> = refs.iter().map(String::as_str).collect();
            let mut watch = Watch::default();
            ter::edit_rate_strings(&h, &r, &mut watch)
        })
    }

    fn references<'py>(
        &self,
        metric: &Bound<'py, PyAny>,
        references: &Bound<'py, PyAny>,
    ) -> Found<(Bound<'py, PyAny>, i64)> {
        let py = metric.py();
        let opts = self.classes.read_metric(metric)?;
        self.guards.check_metric(py, opts)?;
        let (py_refs, num_refs) = input::validate_references(references)?;
        let prepared = build_prepared(metric, opts, &py_refs)?;
        let tok_obj = if matches!(opts, MetricOpts::Bleu { .. } | MetricOpts::Ter { .. }) {
            metric.getattr(intern!(py, "tokenizer"))?
        } else {
            py.None().into_bound(py)
        };
        let py_prepared = Bound::new(py, prepared)?;
        let wrapper = self
            .classes
            .references
            .bind(py)
            .call1((metric, py_prepared, tok_obj))?;
        Ok((wrapper, num_refs))
    }

    fn statistics<'py>(
        &self,
        metric: &Bound<'py, PyAny>,
        hypotheses: &Bound<'py, PyAny>,
        references: &Bound<'py, PyAny>,
    ) -> Found<(Bound<'py, PyList>, usize)> {
        let py = metric.py();
        let opts = self.classes.read_metric(metric)?;
        self.guards.check_metric(py, opts)?;
        let py_hyps = input::validate_hypotheses(hypotheses)?;
        if references.is_none() {
            let cached = self.classes.read_cache(metric, opts)?;
            return score_cached(metric, opts, &py_hyps, cached);
        }
        let (py_refs, num_refs) = input::validate_references(references)?;
        let result = score_uncached(metric, opts, &py_hyps, &py_refs)?;
        metric.setattr(intern!(py, "num_refs"), num_refs)?;
        Ok(result)
    }
}
