//! The options of a finished `BeautifierOptions`.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyString};

use crate::templates::Templates;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Braces {
    Collapse,
    Expand,
    EndExpand,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatorPosition {
    Before,
    After,
    Preserve,
}

/// The texts in a plain list. The length that a subclass of `list` gives can be wrong.
fn names(list: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    let list = list
        .cast_exact::<PyList>()
        .map_err(|_| PyTypeError::new_err("not a list"))?;
    let names = list.iter().map(|name| {
        let name = name
            .cast_into_exact::<PyString>()
            .map_err(|_| PyTypeError::new_err("not a str"))?;
        name.extract()
    });
    names.collect()
}

/// The attributes as Python has them. Anything of another type is left to Python.
#[derive(Debug, FromPyObject)]
pub struct Settings {
    pub eol: String,
    pub end_with_newline: bool,
    pub indent_size: i64,
    pub indent_char: String,
    pub indent_with_tabs: bool,
    pub indent_level: i64,
    pub preserve_newlines: bool,
    pub max_preserve_newlines: i64,
    pub wrap_line_length: i64,
    pub indent_empty_lines: bool,
    #[pyo3(from_py_with = names)]
    pub templating: Vec<String>,
    brace_style: String,
    pub brace_preserve_inline: bool,
    pub unindent_chained_methods: bool,
    pub break_chained_methods: bool,
    pub space_in_paren: bool,
    pub space_in_empty_paren: bool,
    pub jslint_happy: bool,
    pub space_after_anon_function: bool,
    pub space_after_named_function: bool,
    pub keep_array_indentation: bool,
    pub space_before_conditional: bool,
    pub unescape_strings: bool,
    pub e4x: bool,
    pub comma_first: bool,
    operator_position: String,
}

impl Settings {
    /// Whether the sizes are ordinary ones, and no language is on that crashes in the original.
    pub fn is_known(&self) -> bool {
        (0..=64).contains(&self.indent_size)
            && self.indent_level <= 200
            && self.indent_char.len() <= 64
            && !self.templating.iter().any(|name| name == "smarty")
    }

    pub fn templates(&self) -> Templates {
        let has = |language: &str| self.templating.iter().any(|name| name == language);
        Templates {
            django: has("django"),
            erb: has("erb"),
            handlebars: has("handlebars"),
            php: has("php"),
        }
    }

    pub fn braces(&self) -> Braces {
        match self.brace_style.as_str() {
            "expand" => Braces::Expand,
            "end-expand" => Braces::EndExpand,
            "none" => Braces::None,
            _ => Braces::Collapse,
        }
    }

    pub fn operator_position(&self) -> OperatorPosition {
        match self.operator_position.as_str() {
            "after-newline" => OperatorPosition::After,
            "preserve-newline" => OperatorPosition::Preserve,
            _ => OperatorPosition::Before,
        }
    }
}
