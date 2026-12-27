//! Reading JSON values, computing ASCII JSON sizes, and converting lists to dicts.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString};

use crate::copy::is_exact_scalar;
use crate::json::MAX_DEPTH;
use crate::stop::{Found, Stop, Watch};
use crate::text;

/// One key-value pair inside a JSON dict with its serialized key length.
pub struct DictEntry<'py> {
    pub key: Bound<'py, PyString>,
    pub key_size: i64,
    pub value: JsonValue<'py>,
}

/// A validated JSON value with its original Python object and `json.dumps` length.
pub struct JsonValue<'py> {
    pub obj: Bound<'py, PyAny>,
    pub size: i64,
    pub dict: Option<Vec<DictEntry<'py>>>,
}

/// Checked `i64` addition returning `NotMine` on overflow.
pub fn add(a: i64, b: i64) -> Found<i64> {
    a.checked_add(b).ok_or(Stop::NotMine)
}

/// Checked `i64` subtraction returning `NotMine` on overflow.
pub fn sub(a: i64, b: i64) -> Found<i64> {
    a.checked_sub(b).ok_or(Stop::NotMine)
}

/// Implements `RecursiveJsonSplitter._list_to_dict_preprocessing`.
pub fn lists_to_dicts<'py>(data: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
    let mut watch = Watch::default();
    convert(data, 0, &mut watch)
}

fn convert<'py>(
    data: &Bound<'py, PyAny>,
    depth: usize,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    if depth > MAX_DEPTH {
        return Err(Stop::NotMine);
    }
    watch.step()?;
    let py = data.py();
    if let Ok(dict) = data.cast_exact::<PyDict>() {
        let out = PyDict::new(py);
        for (k, v) in dict.iter() {
            if !is_exact_scalar(&k) {
                return Err(Stop::NotMine);
            }
            let next = convert(&v, depth + 1, watch)?;
            out.set_item(k, next)?;
        }
        return Ok(out.into_any());
    }
    if let Ok(list) = data.cast_exact::<PyList>() {
        let out = PyDict::new(py);
        for (index, item) in list.iter().enumerate() {
            let next = convert(&item, depth + 1, watch)?;
            out.set_item(PyString::new(py, &index.to_string()), next)?;
        }
        return Ok(out.into_any());
    }
    if data.is_instance_of::<PyDict>() || data.is_instance_of::<PyList>() {
        return Err(Stop::NotMine);
    }
    Ok(data.clone())
}

/// Reads an exact JSON dict and computes sizes for all descendants.
pub fn read_dict<'py>(
    dict: &Bound<'py, PyDict>,
    depth: usize,
    watch: &mut Watch,
) -> Found<JsonValue<'py>> {
    if depth > MAX_DEPTH {
        return Err(Stop::NotMine);
    }
    watch.step()?;
    let mut total: i64 = 2;
    let mut entries = Vec::with_capacity(dict.len());
    for (index, (k, v)) in dict.iter().enumerate() {
        watch.step()?;
        let key = k.cast_into_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        let key_size = str_size(&key)?;
        let val = read_value(&v, depth + 1, watch)?;
        if index > 0 {
            total = add(total, 2)?;
        }
        total = add(total, add(add(key_size, 2)?, val.size)?)?;
        entries.push(DictEntry {
            key,
            key_size,
            value: val,
        });
    }
    let dict_entries = (!entries.is_empty()).then_some(entries);
    Ok(JsonValue {
        obj: dict.clone().into_any(),
        size: total,
        dict: dict_entries,
    })
}

fn read_value<'py>(
    value: &Bound<'py, PyAny>,
    depth: usize,
    watch: &mut Watch,
) -> Found<JsonValue<'py>> {
    if depth > MAX_DEPTH {
        return Err(Stop::NotMine);
    }
    watch.step()?;
    if value.is_none() {
        return Ok(leaf(value, 4));
    }
    if let Ok(flag) = value.cast_exact::<PyBool>() {
        return Ok(leaf(value, if flag.is_true() { 4 } else { 5 }));
    }
    if let Ok(int_val) = value.cast_exact::<PyInt>() {
        return Ok(leaf(value, int_size(int_val)?));
    }
    if let Ok(float_val) = value.cast_exact::<PyFloat>() {
        return Ok(leaf(value, float_size(float_val)?));
    }
    if let Ok(str_val) = value.cast_exact::<PyString>() {
        return Ok(leaf(value, str_size(str_val)?));
    }
    if let Ok(list_val) = value.cast_exact::<PyList>() {
        return Ok(leaf(value, list_size(list_val, depth, watch)?));
    }
    if let Ok(dict_val) = value.cast_exact::<PyDict>() {
        return read_dict(dict_val, depth, watch);
    }
    Err(Stop::NotMine)
}

fn leaf<'py>(value: &Bound<'py, PyAny>, size: i64) -> JsonValue<'py> {
    JsonValue {
        obj: value.clone(),
        size,
        dict: None,
    }
}

fn str_size(value: &Bound<'_, PyString>) -> Found<i64> {
    let cow = text::read(value)?;
    let mut total: i64 = 2;
    if cow.is_ascii() {
        for byte in cow.bytes() {
            let delta: i64 = match byte {
                b'"' | b'\\' | b'\n' | b'\r' | b'\t' | 0x08 | 0x0C => 2,
                0x00..=0x1F | 0x7F => 6,
                _ => 1,
            };
            total = add(total, delta)?;
        }
        return Ok(total);
    }
    for ch in cow.chars() {
        let code = ch as u32;
        let delta: i64 = match ch {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{0008}' | '\u{000C}' => 2,
            _ if code < 0x20 || code == 0x7F => 6,
            _ if code < 0x7F => 1,
            _ if code <= 0xFFFF => 6,
            _ => 12,
        };
        total = add(total, delta)?;
    }
    Ok(total)
}

fn int_size(value: &Bound<'_, PyInt>) -> Found<i64> {
    if let Ok(num) = value.extract::<i64>() {
        let mut mag = num.unsigned_abs();
        let mut digits: i64 = if num < 0 { 2 } else { 1 };
        while mag >= 10 {
            mag /= 10;
            digits += 1;
        }
        return Ok(digits);
    }
    let text = value.str().map_err(|_| Stop::NotMine)?;
    i64::try_from(text.len()?).map_err(|_| Stop::NotMine)
}

fn float_size(value: &Bound<'_, PyFloat>) -> Found<i64> {
    let num: f64 = value.extract()?;
    if num.is_nan() {
        return Ok(3);
    }
    if num.is_infinite() {
        return Ok(if num.is_sign_negative() { 9 } else { 8 });
    }
    let text = value.repr().map_err(|_| Stop::NotMine)?;
    i64::try_from(text.len()?).map_err(|_| Stop::NotMine)
}

fn list_size(list: &Bound<'_, PyList>, depth: usize, watch: &mut Watch) -> Found<i64> {
    let mut total: i64 = 2;
    for (index, item) in list.iter().enumerate() {
        let elem = read_value(&item, depth + 1, watch)?;
        if index > 0 {
            total = add(total, 2)?;
        }
        total = add(total, elem.size)?;
    }
    Ok(total)
}
