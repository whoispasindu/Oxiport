//! Notices when a program has changed something that the Rust code repeats.

mod content_group;
mod groups;
mod names;
mod page;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;

pub use groups::Modules;
use names::Names;

use crate::stop::Found;

/// Everything in the Python modules and their classes that is watched for changes.
#[derive(Debug)]
pub struct Guard {
    lzw: Vec<Names>,
    run_length: Vec<Names>,
    ascii85: Vec<Names>,
    png: Vec<Names>,
    tiff: Vec<Names>,
    string: Vec<Names>,
    hex_string: Vec<Names>,
    comment: Vec<Names>,
    cmap: Vec<Names>,
    header: Vec<Names>,
    page: Vec<Names>,
    content: Vec<Names>,
    crlf: Vec<Names>,
    display: Vec<Names>,
    is_same: Py<PyAny>,
}

impl Guard {
    /// Captures the current definitions from the watched modules.
    pub fn new(modules: &Modules<'_>, is_same: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            lzw: groups::lzw_group(&modules.filters, &modules.codecs)?,
            run_length: groups::run_length_group(&modules.filters)?,
            ascii85: groups::ascii85_group(&modules.filters)?,
            png: groups::png_group(&modules.predictors)?,
            tiff: groups::tiff_group(&modules.predictors)?,
            string: groups::string_group(&modules.generic_utils)?,
            hex_string: groups::hex_string_group(&modules.generic_utils)?,
            comment: groups::comment_group(&modules.utils)?,
            cmap: groups::cmap_group(modules)?,
            header: groups::header_group(modules)?,
            page: page::group(modules)?,
            content: content_group::content_group(modules)?,
            crlf: groups::crlf_group(&modules.text_extraction)?,
            display: groups::display_group(&modules.text_extraction, &modules.utils)?,
            is_same: is_same.clone().unbind(),
        })
    }

    fn check(&self, py: Python<'_>, group: &[Names]) -> Found<()> {
        let is_same = self.is_same.bind(py);
        group.iter().try_for_each(|names| names.check(is_same))
    }

    /// Checks names needed for LZW decoding.
    pub fn check_lzw(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.lzw)
    }

    /// Checks names needed for RunLength decoding.
    pub fn check_run_length(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.run_length)
    }

    /// Checks names needed for ASCII85 decoding.
    pub fn check_ascii85(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.ascii85)
    }

    /// Checks names needed for PNG predictor decoding.
    pub fn check_png(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.png)
    }

    /// Checks names needed for TIFF predictor decoding.
    pub fn check_tiff(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.tiff)
    }

    /// Checks names needed for literal string scanning.
    pub fn check_string(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.string)
    }

    /// Checks names needed for hex string scanning.
    pub fn check_hex_string(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.hex_string)
    }

    /// Checks names needed for comment skipping.
    pub fn check_comment(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.comment)
    }

    /// Check the mapping limits, decoders and validators.
    pub fn check_cmap(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.cmap)
    }

    /// Check functions used in indirect object headers.
    pub fn check_header(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.header)
    }

    /// Checks the shared PDF object constructors and token readers.
    pub fn check_objects(&self, py: Python<'_>) -> Found<()> {
        self.check_content(py)?;
        self.check_hex_string(py)
    }

    /// Checks definitions bypassed by the page loop.
    pub fn check_page(&self, py: Python<'_>) -> Found<()> {
        self.check_objects(py)?;
        self.check_crlf(py)?;
        self.check_display(py)?;
        self.check(py, &self.page)
    }

    /// Checks names needed for content stream parsing.
    pub fn check_content(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.content)
    }

    /// Checks names needed for `crlf_space_check`.
    pub fn check_crlf(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.crlf)
    }

    /// Checks names needed for `get_display_str`.
    pub fn check_display(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.display)
    }

    /// Visits all stored Python references for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let all = self
            .lzw
            .iter()
            .chain(&self.run_length)
            .chain(&self.ascii85)
            .chain(&self.png)
            .chain(&self.tiff)
            .chain(&self.string)
            .chain(&self.hex_string)
            .chain(&self.comment)
            .chain(&self.cmap)
            .chain(&self.header)
            .chain(&self.page)
            .chain(&self.content)
            .chain(&self.crlf)
            .chain(&self.display);
        for names in all {
            names.traverse(visit)?;
        }
        visit.call(&self.is_same)
    }
}
