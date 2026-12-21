//! Parameter object construction and iCalendar serialization.

use pyo3::exceptions::PyAttributeError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::line::ParamValue;
use crate::state::State;

const ALWAYS_QUOTED: &[&str] = &[
    "ALTREP",
    "DELEGATED-FROM",
    "DELEGATED-TO",
    "DIR",
    "MEMBER",
    "SENT-BY",
    "X-ADDRESS",
    "X-TITLE",
    "LINKREL",
];

enum ParamItem {
    One(String),
    Many(Vec<String>),
}

/// Builds a Parameters object from parsed parameters (keys upper-cased).
pub fn build<'py>(
    py: Python<'py>,
    state: &State,
    params: &[(&str, ParamValue<'_>)],
) -> PyResult<Bound<'py, PyAny>> {
    let dict = state.dict_new(py, &state.types.parameters)?;
    for (key, value) in params {
        let py_key = upper_key(py, key);
        match value {
            ParamValue::One(text) => {
                let py_val = PyString::new(py, text);
                state.set(&dict, py_key.as_any(), py_val.as_any())?;
            }
            ParamValue::Many(items) => {
                let py_val = PyList::new(py, items.iter().copied())?;
                state.set(&dict, py_key.as_any(), py_val.as_any())?;
            }
        }
    }
    Ok(dict)
}

/// Appends `;KEY=VALUE...` for a Parameters object, or returns false (out unchanged) to decline.
pub fn write(
    state: &State,
    params: &Bound<'_, PyAny>,
    sorted: bool,
    out: &mut String,
) -> PyResult<bool> {
    let py = params.py();
    if !params.get_type().is(state.types.parameters.bind(py)) {
        return Ok(false);
    }
    let dict = params.cast::<PyDict>()?;
    if dict.is_empty() {
        return Ok(true);
    }
    if !has_default_quoting(state, params)? {
        return Ok(false);
    }
    let Some(mut items) = collect_items(params, dict, sorted)? else {
        return Ok(false);
    };
    if sorted {
        items.sort_by(|a, b| a.0.cmp(&b.0));
    }
    for (key, value) in items {
        if key == "TZID" && matches!(&value, ParamItem::One(s) if s == "UTC") {
            continue;
        }
        let upper = key.to_ascii_uppercase();
        out.push(';');
        out.push_str(&upper);
        out.push('=');
        write_item(&upper, &value, out);
    }
    Ok(true)
}

fn has_default_quoting(state: &State, params: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = params.py();
    let always = match params.getattr(intern!(py, "always_quoted")) {
        Ok(val) => val,
        Err(err) if err.is_instance_of::<PyAttributeError>(py) => return Ok(false),
        Err(err) => return Err(err),
    };
    if !always.is(state.always_quoted.bind(py)) {
        return Ok(false);
    }
    let also = match params.getattr(intern!(py, "quote_also")) {
        Ok(val) => val,
        Err(err) if err.is_instance_of::<PyAttributeError>(py) => return Ok(false),
        Err(err) => return Err(err),
    };
    Ok(also.is(state.quote_also.bind(py)))
}

fn upper_key<'py>(py: Python<'py>, key: &str) -> Bound<'py, PyString> {
    if key.bytes().all(|b| !b.is_ascii_lowercase()) {
        PyString::new(py, key)
    } else {
        PyString::new(py, &key.to_ascii_uppercase())
    }
}

fn collect_items(
    params: &Bound<'_, PyAny>,
    dict: &Bound<'_, PyDict>,
    sorted: bool,
) -> PyResult<Option<Vec<(String, ParamItem)>>> {
    let mut items = Vec::with_capacity(dict.len());
    if sorted {
        for (key, value) in dict.iter() {
            let Some(entry) = parse_entry(&key, &value)? else {
                return Ok(None);
            };
            items.push(entry);
        }
    } else {
        for key in params.try_iter()? {
            let key = key?;
            let Some(value) = dict.get_item(&key)? else {
                return Ok(None);
            };
            let Some(entry) = parse_entry(&key, &value)? else {
                return Ok(None);
            };
            items.push(entry);
        }
    }
    Ok(Some(items))
}

fn parse_entry(
    key: &Bound<'_, PyAny>,
    value: &Bound<'_, PyAny>,
) -> PyResult<Option<(String, ParamItem)>> {
    if !key.is_instance_of::<PyString>() {
        return Ok(None);
    }
    let Ok(key_cow) = key.cast::<PyString>()?.to_cow() else {
        return Ok(None);
    };
    if !key_cow.is_ascii() {
        return Ok(None);
    }
    let Some(item) = parse_value(&key_cow, value)? else {
        return Ok(None);
    };
    Ok(Some((key_cow.into_owned(), item)))
}

fn parse_value(key: &str, value: &Bound<'_, PyAny>) -> PyResult<Option<ParamItem>> {
    if value.is_instance_of::<PyString>() {
        let Ok(text) = value.cast::<PyString>()?.to_cow() else {
            return Ok(None);
        };
        return Ok(Some(ParamItem::One(text.into_owned())));
    }
    if key.eq_ignore_ascii_case("CN") {
        return Ok(None);
    }
    if value.is_exact_instance_of::<PyList>() {
        let list = value.cast::<PyList>()?;
        return Ok(collect_str_iter(list.iter())?.map(ParamItem::Many));
    }
    if value.is_exact_instance_of::<PyTuple>() {
        let tuple = value.cast::<PyTuple>()?;
        return Ok(collect_str_iter(tuple.iter())?.map(ParamItem::Many));
    }
    Ok(None)
}

fn collect_str_iter<'py>(
    iter: impl Iterator<Item = Bound<'py, PyAny>>,
) -> PyResult<Option<Vec<String>>> {
    let mut out = Vec::new();
    for item in iter {
        if !item.is_instance_of::<PyString>() {
            return Ok(None);
        }
        let Ok(text) = item.cast::<PyString>()?.to_cow() else {
            return Ok(None);
        };
        out.push(text.into_owned());
    }
    Ok(Some(out))
}

fn write_item(upper_key: &str, value: &ParamItem, out: &mut String) {
    let key_always_quoted = ALWAYS_QUOTED.contains(&upper_key);
    match value {
        ParamItem::One(text) => {
            let always_quote =
                key_always_quoted || (upper_key == "CN" && text.contains([' ', '\'']));
            write_escaped_value(text, always_quote, out);
        }
        ParamItem::Many(items) => {
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_escaped_value(item, key_always_quoted, out);
            }
        }
    }
}

fn write_escaped_value(val: &str, always_quote: bool, out: &mut String) {
    let quote = always_quote || val.contains([',', ';', ':', '\u{2019}']);
    if quote {
        out.push('"');
    }
    let bytes = val.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let (repl, step) = match b {
            b'^' => ("^^", 1),
            b'"' => ("^'", 1),
            b'\n' => ("^n", 1),
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => ("^n", 2),
            b'\r' => ("^n", 1),
            _ => {
                i += 1;
                continue;
            }
        };
        if let Some(chunk) = val.get(start..i) {
            out.push_str(chunk);
        }
        out.push_str(repl);
        i += step;
        start = i;
    }
    if let Some(chunk) = val.get(start..) {
        out.push_str(chunk);
    }
    if quote {
        out.push('"');
    }
}
