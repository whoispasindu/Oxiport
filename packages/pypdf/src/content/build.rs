//! Builds Python PDF objects while parsing a stretch of a content stream.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList};

use crate::content::classes::{ContentClasses, EncodingMode};
use crate::content::pdfdoc;
use crate::content::tokens::{self, ArrayItem, NumberKind};
use crate::scan::{self, Scan};
use crate::stop::{Found, Stop, Watch};

pub fn make_number<'py>(
    py: Python<'py>,
    classes: &ContentClasses,
    kind: NumberKind<'_>,
) -> PyResult<Bound<'py, PyAny>> {
    match kind {
        NumberKind::Float(val) => {
            let ctor = classes.float_new.bind(py);
            ctor.call1((&classes.float_object, val))
        }
        NumberKind::IntSmall(val) => {
            let ctor = classes.int_new.bind(py);
            ctor.call1((&classes.number_object, val))
        }
        NumberKind::IntBig(raw) => {
            let ctor = classes.int_new.bind(py);
            ctor.call1((&classes.number_object, PyBytes::new(py, raw)))
        }
    }
}

pub fn make_name<'py>(
    py: Python<'py>,
    classes: &ContentClasses,
    name: &str,
) -> PyResult<Bound<'py, PyAny>> {
    classes.str_new.bind(py).call1((&classes.name_object, name))
}

fn make_pdfdoc_string<'py>(
    py: Python<'py>,
    classes: &ContentClasses,
    raw: &[u8],
) -> PyResult<Bound<'py, PyAny>> {
    let py_raw = PyBytes::new(py, raw);
    let Some(decoded) = pdfdoc::decode_pdfdoc(raw) else {
        let ctor = classes.bytes_new.bind(py);
        return ctor.call1((&classes.byte_string_object, py_raw));
    };
    let ctor = classes.str_new.bind(py);
    let obj = ctor.call1((&classes.text_string_object, decoded))?;
    obj.setattr(intern!(py, "_original_bytes"), py_raw)?;
    obj.setattr(intern!(py, "autodetect_utf16"), false)?;
    obj.setattr(intern!(py, "autodetect_pdfdocencoding"), true)?;
    obj.setattr(intern!(py, "utf16_bom"), classes.empty_bytes.bind(py))?;
    Ok(obj)
}

pub fn make_string<'py>(
    py: Python<'py>,
    classes: &ContentClasses,
    raw: &[u8],
    encoding: EncodingMode,
) -> Found<Bound<'py, PyAny>> {
    match encoding {
        EncodingMode::Bytes => {
            let ctor = classes.bytes_new.bind(py);
            Ok(ctor.call1((&classes.byte_string_object, PyBytes::new(py, raw)))?)
        }
        EncodingMode::Default => {
            if pdfdoc::needs_unicode_detect(raw) {
                let func = classes.create_string_object.bind(py);
                Ok(func.call1((PyBytes::new(py, raw), py.None()))?)
            } else {
                Ok(make_pdfdoc_string(py, classes, raw)?)
            }
        }
        EncodingMode::Other => Err(Stop::NotMine),
    }
}

fn make_array<'py>(
    py: Python<'py>,
    classes: &ContentClasses,
    items: Vec<ArrayItem<'_>>,
    encoding: EncodingMode,
) -> Found<Bound<'py, PyAny>> {
    let arr = classes.array_object.bind(py).call0()?;
    let list = arr.cast::<PyList>().map_err(|_| Stop::NotMine)?;
    for item in items {
        let obj = match item {
            ArrayItem::Number(num) => make_number(py, classes, num)?,
            ArrayItem::Name(name) => make_name(py, classes, name)?,
            ArrayItem::RawString(raw) => make_string(py, classes, &raw, encoding)?,
        };
        list.append(obj)?;
    }
    Ok(arr)
}

/// Mutable state threaded through `parse_stretch`.
pub struct ParseState<'py> {
    pub pos: usize,
    pub operands: Bound<'py, PyList>,
    pub operations: Bound<'py, PyList>,
    pub budget: usize,
    pub array_limit: usize,
    pub encoding: EncodingMode,
}

fn step_string<'py>(
    py: Python<'py>,
    classes: &ContentClasses,
    data: &[u8],
    state: &mut ParseState<'py>,
    is_hex: bool,
) -> Found<bool> {
    let Some(slice) = data.get(state.pos..) else {
        return Ok(false);
    };
    let scanned = if is_hex {
        scan::hex_string::scan(slice, true)
    } else {
        scan::string::scan(slice, true)
    };
    let Scan::Done(raw, used) = scanned else {
        return Ok(false);
    };
    let obj = make_string(py, classes, &raw, state.encoding)?;
    state.operands.append(obj)?;
    state.budget -= 1;
    state.pos += used;
    Ok(true)
}

fn step_array<'py>(
    py: Python<'py>,
    classes: &ContentClasses,
    data: &[u8],
    state: &mut ParseState<'py>,
    watch: &mut Watch,
) -> Found<bool> {
    let allow_strings = state.encoding != EncodingMode::Other;
    let max_items = state.array_limit.min(state.budget - 1);
    let Some((items, next)) =
        tokens::scan_flat_array(data, state.pos, allow_strings, max_items, watch)?
    else {
        return Ok(false);
    };
    let cost = 1 + items.len();
    let arr = make_array(py, classes, items, state.encoding)?;
    state.operands.append(arr)?;
    state.budget -= cost;
    state.pos = next;
    Ok(true)
}

fn step_token<'py>(
    py: Python<'py>,
    classes: &ContentClasses,
    data: &[u8],
    state: &mut ParseState<'py>,
    watch: &mut Watch,
) -> Found<bool> {
    let allow_strings = state.encoding != EncodingMode::Other;
    let Some(&byte) = data.get(state.pos) else {
        return Ok(false);
    };
    match byte {
        b'+' | b',' | b'-' | b'.' | b'0'..=b'9' => {
            let Some((num, next)) = tokens::scan_number(data, state.pos) else {
                return Ok(false);
            };
            state.operands.append(make_number(py, classes, num)?)?;
            state.budget -= 1;
            state.pos = next;
        }
        b'/' => {
            let Some((name, next)) = tokens::scan_simple_name(data, state.pos) else {
                return Ok(false);
            };
            state.operands.append(make_name(py, classes, name)?)?;
            state.budget -= 1;
            state.pos = next;
        }
        b'(' if allow_strings => return step_string(py, classes, data, state, false),
        b'<' if allow_strings && data.get(state.pos + 1) != Some(&b'<') => {
            return step_string(py, classes, data, state, true);
        }
        b'[' => return step_array(py, classes, data, state, watch),
        b if b.is_ascii_alphabetic() || b == b'\'' || b == b'"' => {
            let Some((op, next)) = tokens::scan_operator(data, state.pos) else {
                return Ok(false);
            };
            let op_bytes = PyBytes::new(py, op);
            state.operations.append((&state.operands, op_bytes))?;
            state.operands = PyList::empty(py);
            state.budget -= 1;
            state.pos = next;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Parses one stretch of supported tokens, stopping before any unknown or limit-hitting token.
pub fn parse_stretch<'py>(
    py: Python<'py>,
    classes: &ContentClasses,
    data: &[u8],
    mut state: ParseState<'py>,
) -> Found<(usize, Bound<'py, PyList>, usize)> {
    let mut watch = Watch::default();
    loop {
        watch.step()?;
        state.pos = tokens::skip_pdf_ws(data, state.pos);
        if state.pos >= data.len() || state.budget == 0 {
            break;
        }
        if !step_token(py, classes, data, &mut state, &mut watch)? {
            break;
        }
    }
    Ok((state.pos, state.operands, state.budget))
}
