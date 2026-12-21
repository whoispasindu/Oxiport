//! The settings of `JSON5Encoder`, checked once and kept in Rust.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt, PySet, PyString};

use crate::depth;
use crate::quote::Style;
use crate::write::Encoder;

const MAX_INDENT: usize = 1000;

/// The attributes of `JSON5Encoder` that are either on or off.
pub struct Switches {
    pub skipkeys: bool,
    pub ensure_ascii: bool,
    pub check_circular: bool,
    pub allow_nan: bool,
    pub sort_keys: bool,
    pub quote_keys: bool,
    pub trailing_commas: bool,
    pub allow_duplicate_keys: bool,
}

/// Writes Python objects with the settings of one `JSON5Encoder`.
#[pyclass(frozen)]
pub struct Writer {
    pub indent: Option<String>,
    pub item_separator: String,
    pub kv_separator: String,
    pub quote_style: Style,
    pub switches: Switches,
}

#[pymethods]
impl Writer {
    /// Do the same as `JSON5Encoder.encode(obj, seen, level, as_key=False)`, or return None if
    /// too many calls are nested.
    fn write<'py>(
        &self,
        obj: &Bound<'py, PyAny>,
        seen: &Bound<'py, PySet>,
        level: usize,
        encode_other: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyString>>> {
        let Some(_levels) = depth::enter(depth::CALL) else {
            return Ok(None);
        };
        Encoder::new(self, seen, encode_other)?
            .encode(obj, level)
            .map(Some)
    }
}

impl Switches {
    fn read(encoder: &Bound<'_, PyAny>) -> PyResult<Self> {
        let is_on = |name: &Bound<'_, PyString>| encoder.getattr(name)?.is_truthy();
        let py = encoder.py();
        Ok(Self {
            skipkeys: is_on(intern!(py, "skipkeys"))?,
            ensure_ascii: is_on(intern!(py, "ensure_ascii"))?,
            check_circular: is_on(intern!(py, "check_circular"))?,
            allow_nan: is_on(intern!(py, "allow_nan"))?,
            sort_keys: is_on(intern!(py, "sort_keys"))?,
            quote_keys: is_on(intern!(py, "quote_keys"))?,
            trailing_commas: is_on(intern!(py, "trailing_commas"))?,
            allow_duplicate_keys: is_on(intern!(py, "allow_duplicate_keys"))?,
        })
    }
}

/// Make a [`Writer`] for a `JSON5Encoder`, or return None if one of its settings is unusual.
#[pyfunction]
pub fn writer(encoder: &Bound<'_, PyAny>, quote_style: &str) -> PyResult<Option<Writer>> {
    let py = encoder.py();
    let indent = encoder.getattr(intern!(py, "indent"))?;
    let unit = if indent.is_none() {
        Some(None)
    } else {
        indent_unit(&indent).map(Some)
    };
    let item_separator = plain_text(&encoder.getattr(intern!(py, "item_separator"))?);
    let kv_separator = plain_text(&encoder.getattr(intern!(py, "kv_separator"))?);
    let (Some(indent), Some(item_separator), Some(kv_separator), Some(quote_style)) = (
        unit,
        item_separator,
        kv_separator,
        Style::from_name(quote_style),
    ) else {
        return Ok(None);
    };
    let switches = Switches::read(encoder)?;
    Ok(Some(Writer {
        indent,
        item_separator,
        kv_separator,
        quote_style,
        switches,
    }))
}

/// The text that one level of indentation adds.
fn indent_unit(indent: &Bound<'_, PyAny>) -> Option<String> {
    if !indent.is_exact_instance_of::<PyInt>() && !indent.is_exact_instance_of::<PyBool>() {
        return plain_text(indent);
    }
    let width = usize::try_from(indent.extract::<i64>().ok()?).unwrap_or(0);
    (width <= MAX_INDENT).then(|| " ".repeat(width))
}

fn plain_text(value: &Bound<'_, PyAny>) -> Option<String> {
    Some(
        value
            .cast_exact::<PyString>()
            .ok()?
            .to_cow()
            .ok()?
            .into_owned(),
    )
}
