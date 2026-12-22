//! The arguments of `unparse`.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyInt, PyString, PyTuple};

use crate::stop::{Outcome, Stop};

const WIDEST_INDENT: usize = 100;

/// The arguments of `unparse` apart from the dictionary.
pub struct Options<'py> {
    pub encoding: String,
    pub is_utf8: bool,
    pub full_document: bool,
    pub short_empty_elements: bool,
    pub comment_key: String,
    pub attr_prefix: String,
    pub cdata_key: String,
    pub pretty: bool,
    pub newl: String,
    pub indent: String,
    plain_types: Bound<'py, PyTuple>,
    mapping_types: Bound<'py, PyTuple>,
}

impl<'py> Options<'py> {
    /// Reads the arguments. Unusual ones are left to Python.
    pub fn read(
        encoding: &Bound<'py, PyAny>,
        flags: &[Bound<'py, PyAny>; 2],
        comment_key: &Bound<'py, PyAny>,
        given: &Bound<'py, PyDict>,
        [plain_types, mapping_types]: [Bound<'py, PyTuple>; 2],
    ) -> Outcome<Self> {
        let encoding = text(encoding)?;
        let [full_document, short_empty_elements] = flags;
        let mut options = Self {
            is_utf8: encoding.eq_ignore_ascii_case("utf-8"),
            encoding,
            full_document: flag(full_document)?,
            short_empty_elements: flag(short_empty_elements)?,
            comment_key: text(comment_key)?,
            attr_prefix: "@".to_owned(),
            cdata_key: "#text".to_owned(),
            pretty: false,
            newl: "\n".to_owned(),
            indent: "\t".to_owned(),
            plain_types,
            mapping_types,
        };
        for (name, value) in given {
            options.set(&text(&name)?, &value)?;
        }
        Ok(options)
    }

    fn set(&mut self, name: &str, value: &Bound<'py, PyAny>) -> Outcome<()> {
        match name {
            "attr_prefix" => self.attr_prefix = text(value)?,
            "cdata_key" => self.cdata_key = text(value)?,
            "pretty" => self.pretty = flag(value)?,
            "newl" => self.newl = text(value)?,
            "indent" => self.indent = indent(value)?,
            "preprocessor" | "namespaces" if value.is_none() => {}
            _ => return Err(Stop::LeaveToPython),
        }
        Ok(())
    }

    /// Whether the value has a type whose text comes from Python itself.
    pub fn is_plain(&self, value: &Bound<'_, PyAny>) -> bool {
        has_type(value, &self.plain_types)
    }

    /// Whether the value is one of Python's own dictionaries.
    pub fn is_mapping(&self, value: &Bound<'_, PyAny>) -> bool {
        value.is_exact_instance_of::<PyDict>() || has_type(value, &self.mapping_types)
    }
}

fn has_type(value: &Bound<'_, PyAny>, types: &Bound<'_, PyTuple>) -> bool {
    let kind = value.get_type();
    types.iter().any(|each| each.is(&kind))
}

fn text(value: &Bound<'_, PyAny>) -> Outcome<String> {
    let text = value
        .cast_exact::<PyString>()
        .map_err(|_| Stop::LeaveToPython)?;
    let text = text.to_cow().map_err(|_| Stop::LeaveToPython)?;
    Ok(text.into_owned())
}

fn flag(value: &Bound<'_, PyAny>) -> Outcome<bool> {
    let value = value
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::LeaveToPython)?;
    Ok(value.is_true())
}

fn indent(value: &Bound<'_, PyAny>) -> Outcome<String> {
    if !value.is_exact_instance_of::<PyInt>() {
        return text(value);
    }
    match value.extract::<usize>() {
        Ok(width) if width <= WIDEST_INDENT => Ok(" ".repeat(width)),
        _ => Err(Stop::LeaveToPython),
    }
}
