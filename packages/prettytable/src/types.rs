//! Shared option types and cached Python class handles.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

/// Cached Python class and `wcwidth` function references.
#[derive(Debug)]
pub struct Classes {
    pub pretty_table: Py<PyAny>,
    pub observable_dict: Py<PyAny>,
    pub hrule_style: Py<PyAny>,
    pub vrule_style: Py<PyAny>,
    pub table_style: Py<PyAny>,
    pub block_width: Py<PyAny>,
    pub wcwidth_ljust: Py<PyAny>,
    pub wcwidth_rjust: Py<PyAny>,
    pub wcwidth_center: Py<PyAny>,
    pub wcwidth_wrap: Py<PyAny>,
}

impl Classes {
    /// Captures class and `wcwidth` function objects at initialization time.
    pub fn new(module: &Bound<'_, PyAny>, wcwidth: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            pretty_table: module.get_item("PrettyTable")?.unbind(),
            observable_dict: module.get_item("ObservableDict")?.unbind(),
            hrule_style: module.get_item("HRuleStyle")?.unbind(),
            vrule_style: module.get_item("VRuleStyle")?.unbind(),
            table_style: module.get_item("TableStyle")?.unbind(),
            block_width: module.get_item("_str_block_width")?.unbind(),
            wcwidth_ljust: wcwidth.getattr("ljust")?.unbind(),
            wcwidth_rjust: wcwidth.getattr("rjust")?.unbind(),
            wcwidth_center: wcwidth.getattr("center")?.unbind(),
            wcwidth_wrap: wcwidth.getattr("wrap")?.unbind(),
        })
    }

    /// Visits all stored Python references for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.pretty_table)?;
        visit.call(&self.observable_dict)?;
        visit.call(&self.hrule_style)?;
        visit.call(&self.vrule_style)?;
        visit.call(&self.table_style)?;
        visit.call(&self.block_width)?;
        visit.call(&self.wcwidth_ljust)?;
        visit.call(&self.wcwidth_rjust)?;
        visit.call(&self.wcwidth_center)?;
        visit.call(&self.wcwidth_wrap)
    }
}

/// Column horizontal alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Column vertical alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Middle,
    Bottom,
}

/// Horizontal rule style (`HRuleStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HRule {
    Frame,
    All,
    None,
    Header,
}

/// Vertical rule style (`VRuleStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VRule {
    Frame,
    All,
    None,
}

/// Header capitalization style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderStyle {
    None,
    Cap,
    Title,
    Upper,
    Lower,
}

/// Parsed ASCII integer format specifier (`"%<width>d"`).
#[derive(Debug, Clone, Copy)]
pub struct IntFmt {
    pub width: usize,
    pub zero_pad: bool,
}

/// Per-column formatting metadata read from `self`.
pub struct FormatSpec<'py> {
    pub field_names: Vec<String>,
    pub int_fmt: Vec<Option<IntFmt>>,
    pub float_fmt: Vec<Option<Bound<'py, PyString>>>,
}

/// Junction characters for one horizontal rule position (`top_`, `bottom_`, or middle).
pub struct Junctions {
    pub left: String,
    pub mid: String,
    pub right: String,
}

/// Border and rule character settings for plain-text rendering.
pub struct BorderChars {
    pub opt_vertical: String,
    pub self_vertical: String,
    pub horizontal: String,
    pub header_horizontal: Option<String>,
    pub self_horizontal_align: Option<String>,
    pub self_left_junction: String,
    pub self_right_junction: String,
    pub mid: Junctions,
    pub top: Junctions,
    pub bottom: Junctions,
}

/// Validated state read from a `PrettyTable` instance and `options` dict for `get_string`.
pub struct TextConfig {
    pub field_names: Vec<String>,
    pub selected: Vec<bool>,
    pub align: Vec<Align>,
    pub valign: Vec<VAlign>,
    pub none_fmt: Vec<Option<String>>,
    pub min_width: Vec<Option<usize>>,
    pub max_width: Vec<Option<usize>>,
    pub header: bool,
    pub use_header_width: bool,
    pub header_style: HeaderStyle,
    pub border: bool,
    pub preserve_internal_border: bool,
    pub hrules: HRule,
    pub vrules: VRule,
    pub lpad: usize,
    pub rpad: usize,
    pub min_table_width: Option<usize>,
    pub max_table_width: Option<usize>,
    pub options_title: Option<String>,
    pub effective_title: Option<String>,
    pub is_markdown: bool,
    pub orgmode: bool,
    pub break_on_hyphens: bool,
    pub chars: BorderChars,
}
