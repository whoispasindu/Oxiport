//! Python-callable entry point for the Rust core.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyList;

use crate::copy;
use crate::guard::Guard;
use crate::json::{read, split as json_split};
use crate::length::Lengths;
use crate::markdown::headers;
use crate::markdown::syntax::{self, SyntaxResult};
use crate::merge;
use crate::owner::Owner;
use crate::split::{self, SplitContext};
use crate::stop::{Found, finish};

/// Holds guards, class checks, and cached references for the text splitters.
#[pyclass(frozen, module = "oxiport_langchain_text_splitters._core")]
#[derive(Debug)]
pub struct Library {
    guard: Guard,
    owner: Owner,
    lengths: Lengths,
    logger: Py<PyAny>,
    re_search: Py<PyAny>,
    split_fn: Py<PyAny>,
}

impl Library {
    fn split_context<'a, 'py>(&'a self, py: Python<'py>) -> SplitContext<'a, 'py> {
        SplitContext {
            lengths: &self.lengths,
            logger: self.logger.bind(py),
            re_search: self.re_search.bind(py),
            split_fn: self.split_fn.bind(py),
        }
    }

    fn merge_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        splits: &Bound<'py, PyAny>,
        separator: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyList>> {
        let py = me.py();
        self.guard.check_texts(py)?;
        self.owner.check_merge(me)?;
        merge::merge_py(&self.lengths, self.logger.bind(py), me, splits, separator)
    }

    fn split_once_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyList>> {
        let py = me.py();
        self.guard.check_texts(py)?;
        self.owner.check_split_once(me)?;
        let ctx = self.split_context(py);
        split::split_once(&ctx, me, text)
    }

    fn split_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
        separators: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyList>> {
        let py = me.py();
        self.guard.check_texts(py)?;
        self.owner.check_split(me)?;
        let ctx = self.split_context(py);
        split::split(&ctx, me, text, separators)
    }

    fn split_headers_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyList>> {
        self.guard.check_headers(me.py())?;
        self.owner.check_headers(me)?;
        headers::split_headers(me, text)
    }

    fn split_syntax_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> Found<SyntaxResult<'py>> {
        self.guard.check_syntax(me.py())?;
        self.owner.check_syntax(me)?;
        syntax::split_syntax(me, text)
    }

    fn lists_to_dicts_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyAny>> {
        self.guard.check_json(me.py())?;
        self.owner.check_lists_to_dicts(me)?;
        read::lists_to_dicts(data)
    }

    fn split_json_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyList>> {
        self.guard.check_json(me.py())?;
        self.owner.check_split_json(me)?;
        json_split::split_json(me, data)
    }

    fn deepcopy_found<'py>(&self, value: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
        self.guard.check_copy(value.py())?;
        copy::deepcopy(value)
    }
}

#[pymethods]
impl Library {
    /// Creates the Rust core from the module globals dicts, tokenizer code objects, and guard helper.
    #[new]
    fn new(
        base: &Bound<'_, PyAny>,
        character: &Bound<'_, PyAny>,
        markdown: &Bound<'_, PyAny>,
        json: &Bound<'_, PyAny>,
        tokenizers: &Bound<'_, PyAny>,
        is_same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let py = base.py();
        let re_search = py.import("re")?.getattr("search")?.unbind();
        let logger = base.get_item("logger")?.unbind();
        let split_fn = character.get_item("_split_text_with_regex")?.unbind();
        Ok(Self {
            guard: Guard::new(base, character, markdown, json, is_same)?,
            owner: Owner::new(base, character, markdown, json)?,
            lengths: Lengths::new(py, tokenizers)?,
            logger,
            re_search,
            split_fn,
        })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.guard.traverse(&visit)?;
        self.owner.traverse(&visit)?;
        self.lengths.traverse(&visit)?;
        visit.call(&self.logger)?;
        visit.call(&self.re_search)?;
        visit.call(&self.split_fn)
    }

    /// Merges text splits like `TextSplitter._merge_splits`.
    fn merge<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        splits: &Bound<'py, PyAny>,
        separator: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        finish(self.merge_found(me, splits, separator))
    }

    /// Splits text on one separator like `CharacterTextSplitter.split_text`.
    fn split_once<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        finish(self.split_once_found(me, text))
    }

    /// Recursively splits text like `RecursiveCharacterTextSplitter._split_text`.
    fn split<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
        separators: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        finish(self.split_found(me, text, separators))
    }

    /// Splits Markdown by headers like `MarkdownHeaderTextSplitter.split_text`.
    fn split_headers<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        finish(self.split_headers_found(me, text))
    }

    /// Splits Markdown by syntax like `ExperimentalMarkdownSyntaxTextSplitter.split_text`.
    fn split_syntax<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
    ) -> PyResult<Option<SyntaxResult<'py>>> {
        finish(self.split_syntax_found(me, text))
    }

    /// Converts lists to index-keyed dicts like `RecursiveJsonSplitter._list_to_dict_preprocessing`.
    fn lists_to_dicts<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.lists_to_dicts_found(me, data))
    }

    /// Splits a JSON dict like `RecursiveJsonSplitter._json_split`.
    fn split_json<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        finish(self.split_json_found(me, data))
    }

    /// Deep-copies plain metadata containers like `copy.deepcopy`.
    fn deepcopy<'py>(&self, value: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.deepcopy_found(value))
    }
}
