//! Python-facing `Library` class connecting `_fast.py` to the Rust core.

pub mod convert;
mod filters;
mod scan;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::content::{self, ContentClasses, ParseArgs, ParseResult};
use crate::guard::{Guard, Modules};
use crate::stop::finish;
use crate::text::crlf::{self, CrlfResult};

/// Holds watched references and exposes the fast paths to Python.
#[pyclass(frozen, module = "oxiport_pypdf._core")]
#[derive(Debug)]
pub struct Library {
    pub(crate) guard: Guard,
    pub(crate) content: ContentClasses,
    pub(crate) bytes_io: Py<PyAny>,
}

#[pymethods]
impl Library {
    #[new]
    fn new(modules: &Bound<'_, PyAny>, is_same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = modules.py();
        let mods = Modules::from_mapping(modules)?;
        let guard = Guard::new(&mods, is_same)?;
        let content = ContentClasses::new(py, &mods)?;
        let bytes_io = py.import("io")?.getattr("BytesIO")?.unbind();
        Ok(Self {
            guard,
            content,
            bytes_io,
        })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.guard.traverse(&visit)?;
        self.content.traverse(&visit)?;
        visit.call(&self.bytes_io)
    }

    /// Expands a complete ToUnicode range without a destination array.
    fn parse_bfrange(
        &self,
        line: &Bound<'_, PyAny>,
        map: &Bound<'_, PyAny>,
        entries: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        finish(
            self.guard
                .check_cmap(line.py())
                .and_then(|()| crate::cmap::parse(line, map, entries, true)),
        )
    }

    /// Expands a line of ToUnicode character pairs.
    fn parse_bfchar(
        &self,
        line: &Bound<'_, PyAny>,
        map: &Bound<'_, PyAny>,
        entries: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        finish(
            self.guard
                .check_cmap(line.py())
                .and_then(|()| crate::cmap::parse(line, map, entries, false)),
        )
    }

    /// Reads a standard indirect object header from BytesIO.
    fn read_object_header(&self, stream: &Bound<'_, PyAny>) -> PyResult<Option<(u64, u64)>> {
        finish(self.guard.check_header(stream.py()).and_then(|()| {
            crate::scan::stream::scan_bytes_io(
                stream,
                &self.bytes_io,
                64,
                crate::objects::header::scan,
            )
        }))
    }

    /// Read an array at its opening bracket or dictionary entries after the opening delimiters.
    fn read_object<'py>(
        &self,
        stream: &Bound<'py, PyAny>,
        pdf: &Bound<'py, PyAny>,
        forced: &Bound<'py, PyAny>,
        budget: &Bound<'py, PyAny>,
        entries: bool,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.object(stream, pdf, forced, budget, entries))
    }

    /// Extracts a temporary byte-encoded content stream without visitors.
    fn extract_page(
        &self,
        data: &Bound<'_, PyAny>,
        angles: &Bound<'_, PyAny>,
        resources: &Bound<'_, PyAny>,
        fonts: &Bound<'_, PyAny>,
        callback: &Bound<'_, PyAny>,
    ) -> PyResult<Option<String>> {
        finish(self.page(data, angles, resources, fonts, callback))
    }

    /// Decodes an LZW stream for `LZWDecode`, or returns `None`.
    #[pyo3(name = "lzw_decode")]
    fn py_lzw_decode<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        limit: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        finish(self.lzw_found(data, limit))
    }

    /// Decodes a RunLength stream, or returns `None` when Python must handle it.
    #[pyo3(name = "run_length_decode")]
    fn py_run_length_decode<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        limit: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        finish(self.run_length_found(data, limit))
    }

    /// Decodes an ASCII85 stream, or returns `None` when Python must handle it.
    #[pyo3(name = "ascii85_decode")]
    fn py_ascii85_decode<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        limit: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        finish(self.ascii85_found(data, limit))
    }

    /// Reverses PNG row predictors, or returns `None` when Python must handle it.
    #[pyo3(name = "png_decode")]
    fn py_png_decode<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        columns: &Bound<'py, PyAny>,
        row_length: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        finish(self.predictor_found(data, columns, row_length, true))
    }

    /// Reverses the TIFF horizontal predictor, or returns `None`.
    #[pyo3(name = "tiff_decode")]
    fn py_tiff_decode<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        columns: &Bound<'py, PyAny>,
        row_length: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        finish(self.predictor_found(data, columns, row_length, false))
    }

    /// Reads raw bytes of a PDF literal string from a `BytesIO`, or returns `None`.
    #[pyo3(name = "read_string_from_stream")]
    fn py_read_string_from_stream<'py>(
        &self,
        stream: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        finish(self.read_string_found(stream))
    }

    /// Skips a single PDF comment in a `BytesIO`, returning `True` or `None`.
    #[pyo3(name = "skip_over_comment")]
    fn py_skip_over_comment(&self, stream: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
        finish(self.skip_comment_found(stream))
    }

    /// Skips consecutive PDF comments in a `BytesIO`, returning `True` or `None`.
    #[pyo3(name = "skip_over_comments")]
    fn py_skip_over_comments(
        &self,
        stream: &Bound<'_, PyAny>,
        limit: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        finish(self.skip_comments_found(stream, limit))
    }

    /// Parses one stretch of a PDF content stream, or returns `None`.
    #[pyo3(name = "parse_content_stream")]
    fn py_parse_content_stream<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        position: &Bound<'py, PyAny>,
        operands: &Bound<'py, PyAny>,
        operations: &Bound<'py, PyAny>,
        remaining_budget: &Bound<'py, PyAny>,
        options: (Option<Bound<'py, PyAny>>, Option<Bound<'py, PyAny>>),
    ) -> PyResult<Option<ParseResult<'py>>> {
        finish((|| {
            self.guard.check_content(data.py())?;
            let args = ParseArgs {
                data,
                position,
                operands,
                operations,
                remaining_budget,
                forced_encoding: options.0.as_ref(),
                array_limit: options.1.as_ref(),
            };
            content::parse(&self.content, args)
        })())
    }

    /// Runs `_text_extraction.crlf_space_check` in Rust, or returns `None`.
    #[pyo3(name = "text_crlf_space_check")]
    fn py_text_crlf_space_check<'py>(
        &self,
        texts: &Bound<'py, PyAny>,
        matrices: &Bound<'py, PyAny>,
        orientations: &Bound<'py, PyAny>,
        metrics: &Bound<'py, PyAny>,
        line_span: &Bound<'py, PyAny>,
        has_visitor: &Bound<'py, PyAny>,
    ) -> PyResult<Option<CrlfResult<'py>>> {
        finish((|| {
            self.guard.check_crlf(texts.py())?;
            crlf::crlf_space_check(
                texts,
                matrices,
                orientations,
                metrics,
                line_span,
                has_visitor,
            )
        })())
    }
}
