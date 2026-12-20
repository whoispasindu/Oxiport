use std::borrow::Cow;
use std::fmt::Write;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyFloat, PyList, PyString, PyTuple};
use pyo3::{IntoPyObjectExt, intern};

use crate::header::Names;
use crate::source::{Result, Stop};
use crate::text;

/// EXIF field types matching `exifread.tags.fields.FieldType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FieldType {
    /// Proprietary / synthetic field type (0).
    Proprietary = 0,
    /// Unsigned 8-bit integer (1).
    Byte = 1,
    /// NUL-terminated ASCII/UTF-8 string (2).
    Ascii = 2,
    /// Unsigned 16-bit integer (3).
    Short = 3,
    /// Unsigned 32-bit integer (4).
    Long = 4,
    /// Unsigned rational of two 32-bit integers (5).
    Ratio = 5,
    /// Signed 8-bit integer (6).
    SignedByte = 6,
    /// Undefined byte sequence (7).
    Undefined = 7,
    /// Signed 16-bit integer (8).
    SignedShort = 8,
    /// Signed 32-bit integer (9).
    SignedLong = 9,
    /// Signed rational of two 32-bit integers (10).
    SignedRatio = 10,
    /// 32-bit IEEE 754 float (11).
    Float32 = 11,
    /// 64-bit IEEE 754 float (12).
    Float64 = 12,
    /// 32-bit IFD offset (13).
    Ifd = 13,
}

impl FieldType {
    /// Convert a raw TIFF field type ID into a `FieldType`.
    pub const fn from_id(id: i64) -> Option<Self> {
        match id {
            0 => Some(Self::Proprietary),
            1 => Some(Self::Byte),
            2 => Some(Self::Ascii),
            3 => Some(Self::Short),
            4 => Some(Self::Long),
            5 => Some(Self::Ratio),
            6 => Some(Self::SignedByte),
            7 => Some(Self::Undefined),
            8 => Some(Self::SignedShort),
            9 => Some(Self::SignedLong),
            10 => Some(Self::SignedRatio),
            11 => Some(Self::Float32),
            12 => Some(Self::Float64),
            13 => Some(Self::Ifd),
            _ => None,
        }
    }

    /// Return the byte size of one element of this field type.
    pub const fn type_length(self) -> i64 {
        match self {
            Self::Proprietary => 0,
            Self::Byte | Self::Ascii | Self::SignedByte | Self::Undefined => 1,
            Self::Short | Self::SignedShort => 2,
            Self::Long | Self::SignedLong | Self::Float32 | Self::Ifd => 4,
            Self::Ratio | Self::SignedRatio | Self::Float64 => 8,
        }
    }

    /// Return whether integer values for this field type are signed.
    pub const fn is_signed(self) -> bool {
        matches!(
            self,
            Self::SignedByte | Self::SignedShort | Self::SignedLong | Self::SignedRatio
        )
    }

    /// Return whether this field type is a ratio type.
    pub const fn is_ratio(self) -> bool {
        matches!(self, Self::Ratio | Self::SignedRatio)
    }

    /// Return whether this field type is a floating-point type.
    pub const fn is_float(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }

    /// Return the index (0..=13) into `field_types`.
    pub const fn index(self) -> usize {
        match self {
            Self::Proprietary => 0,
            Self::Byte => 1,
            Self::Ascii => 2,
            Self::Short => 3,
            Self::Long => 4,
            Self::Ratio => 5,
            Self::SignedByte => 6,
            Self::Undefined => 7,
            Self::SignedShort => 8,
            Self::SignedLong => 9,
            Self::SignedRatio => 10,
            Self::Float32 => 11,
            Self::Float64 => 12,
            Self::Ifd => 13,
        }
    }
}

/// Native decoded EXIF field values.
#[derive(Debug, Clone)]
pub enum Values {
    /// Sequence of integer values.
    Ints(Vec<i64>),
    /// Sequence of reduced `(numerator, denominator)` ratio pairs.
    Ratios(Vec<(i64, i64)>),
    /// Sequence of floating-point values (stored as 1-tuples in Python).
    Floats(Vec<f64>),
    /// Decoded UTF-8 string value.
    Text(String),
    /// Raw undecodable ASCII field bytes.
    Bytes(Vec<u8>),
}

impl Values {
    /// Return the Python `len(values)` of this value collection.
    pub fn len(&self) -> usize {
        match self {
            Self::Ints(v) => v.len(),
            Self::Ratios(v) => v.len(),
            Self::Floats(v) => v.len(),
            Self::Text(s) => s.chars().count(),
            Self::Bytes(b) => b.len(),
        }
    }

    /// Return whether this value collection is empty.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Ints(v) => v.is_empty(),
            Self::Ratios(v) => v.is_empty(),
            Self::Floats(v) => v.is_empty(),
            Self::Text(s) => s.is_empty(),
            Self::Bytes(b) => b.is_empty(),
        }
    }
}

/// Printable tag value, either native Rust text or an arbitrary Python object.
pub enum Printable<'py> {
    /// Native Rust string.
    Str(String),
    /// Arbitrary Python object returned by a callable.
    Py(Bound<'py, PyAny>),
}

impl<'py> Printable<'py> {
    /// Convert into a Python object.
    pub fn into_py(self, py: Python<'py>) -> Bound<'py, PyAny> {
        match self {
            Self::Str(s) => PyString::new(py, &s).into_any(),
            Self::Py(obj) => obj,
        }
    }

    /// Check equality with a Rust string using Python semantics when needed.
    pub fn eq_str(&self, expected: &str) -> Result<bool> {
        match self {
            Self::Str(s) => Ok(s == expected),
            Self::Py(obj) => Ok(obj.eq(expected)?),
        }
    }
}

/// Reduce a ratio using Python `Ratio` / `Fraction` semantics.
pub fn reduce_ratio(num: i64, den: i64) -> (i64, i64) {
    if den == 0 {
        return (num, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    let g = gcd(num.unsigned_abs(), den.unsigned_abs());
    let n = i128::from(num) / i128::from(g);
    let d = i128::from(den) / i128::from(g);
    let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
    match (i64::try_from(n), i64::try_from(d)) {
        (Ok(rn), Ok(rd)) => (rn, rd),
        _ => (num, den),
    }
}

const fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Format a reduced ratio matching `str(Ratio(num, den))`.
pub fn format_ratio(num: i64, den: i64) -> String {
    let mut out = String::new();
    write_ratio(&mut out, num, den);
    out
}

fn write_ratio(out: &mut String, num: i64, den: i64) {
    if den == 1 {
        let _ = write!(out, "{num}");
    } else {
        let _ = write!(out, "{num}/{den}");
    }
}

/// Decode a contiguous byte slice into `count` integers, padding EOF with zeros.
/// Returns the decoded integers and an optional truncated slice length if EOF cut an element.
pub fn decode_ints_block(
    buf: &[u8],
    type_length: usize,
    signed: bool,
    little_endian: bool,
    count: usize,
) -> Result<(Vec<i64>, Option<usize>)> {
    let mut out = Vec::new();
    out.try_reserve_exact(count).map_err(|_| Stop::Declined)?;
    let mut truncated = None;

    match type_length {
        1 => {
            if signed {
                for &b in buf.iter().take(count) {
                    out.push(i64::from(i8::from_ne_bytes([b])));
                }
            } else {
                for &b in buf.iter().take(count) {
                    out.push(i64::from(b));
                }
            }
        }
        2 => {
            let (chunks, rest) = buf.as_chunks::<2>();
            for &chunk in chunks.iter().take(count) {
                out.push(decode_i16_or_u16(chunk, signed, little_endian));
            }
            if out.len() < count && !rest.is_empty() {
                truncated = Some(rest.len());
            }
        }
        4 => {
            let (chunks, rest) = buf.as_chunks::<4>();
            for &chunk in chunks.iter().take(count) {
                out.push(decode_i32_or_u32(chunk, signed, little_endian));
            }
            if out.len() < count && !rest.is_empty() {
                truncated = Some(rest.len());
            }
        }
        _ => {}
    }

    out.resize(count, 0);
    Ok((out, truncated))
}

/// Decode a 2-byte integer with sign and endianness.
pub fn decode_i16_or_u16(arr: [u8; 2], signed: bool, little_endian: bool) -> i64 {
    match (signed, little_endian) {
        (false, true) => i64::from(u16::from_le_bytes(arr)),
        (false, false) => i64::from(u16::from_be_bytes(arr)),
        (true, true) => i64::from(i16::from_le_bytes(arr)),
        (true, false) => i64::from(i16::from_be_bytes(arr)),
    }
}

/// Decode a 4-byte integer with sign and endianness.
pub fn decode_i32_or_u32(arr: [u8; 4], signed: bool, little_endian: bool) -> i64 {
    match (signed, little_endian) {
        (false, true) => i64::from(u32::from_le_bytes(arr)),
        (false, false) => i64::from(u32::from_be_bytes(arr)),
        (true, true) => i64::from(i32::from_le_bytes(arr)),
        (true, false) => i64::from(i32::from_be_bytes(arr)),
    }
}

/// Format a slice of ints as a Python list literal with a custom closing suffix.
pub fn format_int_list(vals: &[i64], suffix: &str) -> String {
    let mut out = String::from("[");
    for (idx, &v) in vals.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "{v}");
    }
    out.push_str(suffix);
    out
}

/// Format a slice of ratios as a Python list literal with a custom closing suffix.
pub fn format_ratio_list(vals: &[(i64, i64)], suffix: &str) -> String {
    let mut out = String::from("[");
    for (idx, &(n, d)) in vals.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        write_ratio(&mut out, n, d);
    }
    out.push_str(suffix);
    out
}

/// Construct a Python `Ratio` object via `object.__new__(Ratio)`.
pub fn make_py_ratio<'py>(
    py: Python<'py>,
    names: &Names,
    num: i64,
    den: i64,
) -> Result<Bound<'py, PyAny>> {
    let obj = names.object_new.bind(py).call1((names.ratio.bind(py),))?;
    obj.setattr(intern!(py, "_numerator"), num)?;
    obj.setattr(intern!(py, "_denominator"), den)?;
    Ok(obj)
}

fn make_float_tuple<'py>(py: Python<'py>, val: f64) -> Result<Bound<'py, PyTuple>> {
    let py_float = PyFloat::new(py, val).into_any();
    Ok(PyTuple::new(py, [py_float])?)
}

fn floats_to_py_list<'py>(py: Python<'py>, vals: &[f64]) -> Result<Bound<'py, PyList>> {
    let mut items = Vec::with_capacity(vals.len());
    for &f in vals {
        items.push(make_float_tuple(py, f)?.into_any());
    }
    Ok(PyList::new(py, items)?)
}

/// Convert native `Values` into its corresponding Python object.
pub fn values_to_py<'py>(
    py: Python<'py>,
    names: &Names,
    values: &Values,
) -> Result<Bound<'py, PyAny>> {
    match values {
        Values::Ints(v) => Ok(PyList::new(py, v.iter().copied())?.into_any()),
        Values::Ratios(v) => {
            let mut items = Vec::with_capacity(v.len());
            for &(n, d) in v {
                items.push(make_py_ratio(py, names, n, d)?);
            }
            Ok(PyList::new(py, items)?.into_any())
        }
        Values::Floats(v) => Ok(floats_to_py_list(py, v)?.into_any()),
        Values::Text(s) => Ok(PyString::new(py, s).into_any()),
        Values::Bytes(b) => Ok(PyBytes::new(py, b).into_any()),
    }
}

fn drop_last_char(s: &str) -> &str {
    let mut chars = s.chars();
    chars.next_back();
    chars.as_str()
}

/// Compute the default printable string matching `_get_printable_for_field`.
pub fn default_printable<'py>(
    py: Python<'py>,
    count: i64,
    values: &Values,
    field_type: FieldType,
    truncate_tags: bool,
) -> Result<String> {
    if count == 1 && field_type != FieldType::Ascii {
        return match values {
            Values::Ints(v) => v.first().ok_or(Stop::Declined).map(ToString::to_string),
            Values::Ratios(v) => v
                .first()
                .ok_or(Stop::Declined)
                .map(|&(n, d)| format_ratio(n, d)),
            Values::Floats(v) => {
                let &f = v.first().ok_or(Stop::Declined)?;
                let tup = make_float_tuple(py, f)?;
                Ok(tup.str()?.to_cow()?.into_owned())
            }
            Values::Text(s) => s
                .chars()
                .next()
                .ok_or(Stop::Declined)
                .map(|c| c.to_string()),
            Values::Bytes(b) => b.first().ok_or(Stop::Declined).map(ToString::to_string),
        };
    }

    if count > 50 && values.len() > 20 && !matches!(values, Values::Text(_)) {
        if truncate_tags {
            return match values {
                Values::Ints(v) => Ok(format_int_list(v.get(..20).unwrap_or(v), ", ... ]")),
                Values::Ratios(v) => Ok(format_ratio_list(v.get(..20).unwrap_or(v), ", ... ]")),
                Values::Floats(v) => {
                    let list = floats_to_py_list(py, v.get(..20).unwrap_or(v))?;
                    let s = list.str()?.to_cow()?.into_owned();
                    let mut out = drop_last_char(&s).to_owned();
                    out.push_str(", ... ]");
                    Ok(out)
                }
                Values::Bytes(b) => {
                    let sub = PyBytes::new(py, b.get(..20).unwrap_or(b));
                    let s = sub.str()?.to_cow()?.into_owned();
                    let mut out = drop_last_char(&s).to_owned();
                    out.push_str(", ... ]");
                    Ok(out)
                }
                Values::Text(s) => Ok(s.clone()),
            };
        }
        let cut = values.len().saturating_sub(1);
        return match values {
            Values::Ints(v) => Ok(format_int_list(v.get(..cut).unwrap_or(v), "]")),
            Values::Ratios(v) => Ok(format_ratio_list(v.get(..cut).unwrap_or(v), "]")),
            Values::Floats(v) => {
                let list = floats_to_py_list(py, v.get(..cut).unwrap_or(v))?;
                Ok(list.str()?.to_cow()?.into_owned())
            }
            Values::Bytes(b) => {
                let sub = PyBytes::new(py, b.get(..cut).unwrap_or(b));
                Ok(sub.str()?.to_cow()?.into_owned())
            }
            Values::Text(s) => Ok(s.clone()),
        };
    }

    match values {
        Values::Text(s) => Ok(s.clone()),
        Values::Bytes(b) => Ok(PyBytes::new(py, b).str()?.to_cow()?.into_owned()),
        Values::Ints(v) => Ok(format_int_list(v, "]")),
        Values::Ratios(v) => Ok(format_ratio_list(v, "]")),
        Values::Floats(v) => {
            let list = floats_to_py_list(py, v)?;
            Ok(list.str()?.to_cow()?.into_owned())
        }
    }
}

/// Join `mapping.get(val, repr(val))` for every element in `values`.
pub fn map_printable<'py>(
    py: Python<'py>,
    names: &Names,
    mapping: &Bound<'py, PyDict>,
    values: &Values,
) -> Result<Printable<'py>> {
    if let Values::Ints(v) = values
        && let [only] = v.as_slice()
    {
        return match mapping.get_item(*only)? {
            Some(found) => {
                let s = found.cast_exact::<PyString>().map_err(|_| Stop::Declined)?;
                Ok(Printable::Py(s.clone().into_any()))
            }
            None => Ok(Printable::Str(only.to_string())),
        };
    }

    let mut out = String::new();
    match values {
        Values::Ints(v) => {
            for &val in v {
                append_mapped_int(&mut out, mapping, val)?;
            }
        }
        Values::Bytes(b) => {
            for &byte in b {
                append_mapped_int(&mut out, mapping, i64::from(byte))?;
            }
        }
        Values::Ratios(v) => {
            for &(n, d) in v {
                if d == 1 {
                    append_mapped_int(&mut out, mapping, n)?;
                } else {
                    let ratio_py = make_py_ratio(py, names, n, d)?;
                    if let Some(found) = mapping.get_item(&ratio_py)? {
                        let s = found.cast_exact::<PyString>().map_err(|_| Stop::Declined)?;
                        out.push_str(&s.to_cow()?);
                    } else {
                        write_ratio(&mut out, n, d);
                    }
                }
            }
        }
        Values::Floats(v) => {
            for &f in v {
                let tup = make_float_tuple(py, f)?;
                append_mapped_py(&mut out, mapping, tup.as_any())?;
            }
        }
        Values::Text(s) => {
            let mut ch_buf = [0u8; 4];
            for ch in s.chars() {
                let ch_str = PyString::new(py, ch.encode_utf8(&mut ch_buf));
                append_mapped_py(&mut out, mapping, ch_str.as_any())?;
            }
        }
    }
    Ok(Printable::Str(out))
}

fn append_mapped_int(out: &mut String, mapping: &Bound<'_, PyDict>, val: i64) -> Result<()> {
    if let Some(found) = mapping.get_item(val)? {
        let s = found.cast_exact::<PyString>().map_err(|_| Stop::Declined)?;
        out.push_str(&s.to_cow()?);
    } else {
        let _ = write!(out, "{val}");
    }
    Ok(())
}

fn append_mapped_py(
    out: &mut String,
    mapping: &Bound<'_, PyDict>,
    val: &Bound<'_, PyAny>,
) -> Result<()> {
    if let Some(found) = mapping.get_item(val)? {
        let s = found.cast_exact::<PyString>().map_err(|_| Stop::Declined)?;
        out.push_str(&s.to_cow()?);
    } else {
        out.push_str(&val.repr()?.to_cow()?);
    }
    Ok(())
}

/// Convert a proprietary printable Rust string to a builtin Python value.
pub fn convert_proprietary_str<'py>(py: Python<'py>, printable: &str) -> Bound<'py, PyAny> {
    if printable.is_empty() || printable == "[]" {
        py.None().into_bound(py)
    } else {
        PyString::new(py, printable).into_any()
    }
}

/// Convert a proprietary printable Python object to a builtin Python value.
pub fn convert_proprietary_py<'py>(
    py: Python<'py>,
    printable: &Bound<'py, PyAny>,
) -> Result<Bound<'py, PyAny>> {
    if !printable.is_truthy()? || printable.eq("[]")? {
        Ok(py.None().into_bound(py))
    } else {
        Ok(printable.clone())
    }
}

/// Convert a tag's values directly to a builtin Python value matching `serialize.py`.
pub fn convert_to_builtin<'py>(
    py: Python<'py>,
    full_key: &str,
    field_type: FieldType,
    values: &Values,
    printable: &Printable<'py>,
    prefer_printable: bool,
) -> Result<Bound<'py, PyAny>> {
    if prefer_printable || field_type == FieldType::Proprietary {
        return match printable {
            Printable::Str(s) => Ok(convert_proprietary_str(py, s)),
            Printable::Py(obj) => convert_proprietary_py(py, obj),
        };
    }

    match field_type {
        FieldType::Proprietary => match printable {
            Printable::Str(s) => Ok(convert_proprietary_str(py, s)),
            Printable::Py(obj) => convert_proprietary_py(py, obj),
        },
        FieldType::Byte | FieldType::Ifd => convert_bytes(py, full_key, values),
        FieldType::Ascii => convert_ascii(py, full_key, values),
        FieldType::Short
        | FieldType::Long
        | FieldType::SignedByte
        | FieldType::SignedShort
        | FieldType::SignedLong
        | FieldType::Float32
        | FieldType::Float64 => convert_numeric(py, values),
        FieldType::Ratio | FieldType::SignedRatio => convert_ratio(py, values),
        FieldType::Undefined => convert_undefined(py, values),
    }
}

fn convert_ascii<'py>(
    py: Python<'py>,
    full_key: &str,
    values: &Values,
) -> Result<Bound<'py, PyAny>> {
    match values {
        Values::Text(s) => {
            let mut text_val: Cow<'_, str> = Cow::Borrowed(s);
            if full_key.contains("DateTime")
                && s.chars().count() == 19
                && s.bytes().filter(|&b| b == b':').count() == 4
            {
                text_val = Cow::Owned(s.replacen(':', "-", 2));
            } else if full_key == "GPS GPSDate"
                && s.chars().count() == 10
                && s.bytes().filter(|&b| b == b':').count() == 2
            {
                text_val = Cow::Owned(s.replace(':', "-"));
            }
            let stripped = text::py_str_strip(&text_val);
            if stripped.is_empty() {
                Ok(py.None().into_bound(py))
            } else {
                Ok(PyString::new(py, stripped).into_any())
            }
        }
        Values::Bytes(b) => {
            if (full_key.contains("DateTime") && b.len() == 19)
                || (full_key == "GPS GPSDate" && b.len() == 10)
            {
                return Err(Stop::Declined);
            }
            let stripped = text::py_bytes_strip_ascii_ws(b);
            if stripped.is_empty() {
                return Ok(py.None().into_bound(py));
            }
            match std::str::from_utf8(stripped) {
                Ok(s) => Ok(PyString::new(py, s).into_any()),
                Err(_) => Ok(PyBytes::new(py, stripped).into_any()),
            }
        }
        _ => Err(Stop::Declined),
    }
}

fn convert_undefined<'py>(py: Python<'py>, values: &Values) -> Result<Bound<'py, PyAny>> {
    let Values::Ints(ints) = values else {
        return Err(Stop::Declined);
    };
    if ints.len() == 1
        && let Some(&first) = ints.first()
    {
        return Ok(first.into_bound_py_any(py)?);
    }
    ints_to_bytes_or_str(py, ints)
}

fn convert_bytes<'py>(
    py: Python<'py>,
    full_key: &str,
    values: &Values,
) -> Result<Bound<'py, PyAny>> {
    let Values::Ints(ints) = values else {
        return Err(Stop::Declined);
    };
    if ints.len() == 1
        && let Some(&first) = ints.first()
    {
        return Ok(first.into_bound_py_any(py)?);
    }
    if full_key == "GPS GPSVersionID" {
        let mut out = String::new();
        for (idx, &v) in ints.iter().enumerate() {
            if idx > 0 {
                out.push('.');
            }
            let _ = write!(out, "{v}");
        }
        return Ok(PyString::new(py, &out).into_any());
    }
    ints_to_bytes_or_str(py, ints)
}

fn ints_to_bytes_or_str<'py>(py: Python<'py>, ints: &[i64]) -> Result<Bound<'py, PyAny>> {
    let mut raw = Vec::with_capacity(ints.len());
    for &val in ints {
        raw.push(u8::try_from(val).map_err(|_| Stop::Declined)?);
    }
    let stripped = text::py_bytes_strip_space_nul(&raw);
    if stripped.is_empty() {
        return Ok(py.None().into_bound(py));
    }
    match std::str::from_utf8(stripped) {
        Ok(s) => Ok(PyString::new(py, s).into_any()),
        Err(_) => Ok(PyBytes::new(py, stripped).into_any()),
    }
}

fn convert_numeric<'py>(py: Python<'py>, values: &Values) -> Result<Bound<'py, PyAny>> {
    match values {
        Values::Ints(v) => match v.as_slice() {
            [] => Ok(py.None().into_bound(py)),
            [only] => Ok((*only).into_bound_py_any(py)?),
            _ => Ok(PyList::new(py, v.iter().copied())?.into_any()),
        },
        Values::Floats(v) => match v.as_slice() {
            [] => Ok(py.None().into_bound(py)),
            [only] => Ok(make_float_tuple(py, *only)?.into_any()),
            _ => Ok(floats_to_py_list(py, v)?.into_any()),
        },
        _ => Err(Stop::Declined),
    }
}

fn convert_ratio<'py>(py: Python<'py>, values: &Values) -> Result<Bound<'py, PyAny>> {
    match values {
        Values::Ratios(v) => match v.as_slice() {
            [] => Ok(py.None().into_bound(py)),
            [(n, d)] => convert_ratio_item(py, *n, *d),
            _ => {
                let mut items = Vec::with_capacity(v.len());
                for &(n, d) in v {
                    items.push(convert_ratio_item(py, n, d)?);
                }
                Ok(PyList::new(py, items)?.into_any())
            }
        },
        Values::Ints(v) if v.is_empty() => Ok(py.None().into_bound(py)),
        _ => Err(Stop::Declined),
    }
}

fn i64_to_f64_exact(v: i64) -> Option<f64> {
    if let Ok(u) = u32::try_from(v) {
        Some(f64::from(u))
    } else if let Ok(i) = i32::try_from(v) {
        Some(f64::from(i))
    } else {
        None
    }
}

fn convert_ratio_item<'py>(py: Python<'py>, num: i64, den: i64) -> Result<Bound<'py, PyAny>> {
    if den == 0 || den == 1 {
        return Ok(num.into_bound_py_any(py)?);
    }
    let nf = i64_to_f64_exact(num).ok_or(Stop::Declined)?;
    let df = i64_to_f64_exact(den).ok_or(Stop::Declined)?;
    let val = nf / df;
    if val.is_finite() && val.fract() == 0.0 {
        return Err(Stop::Declined);
    }
    Ok(PyFloat::new(py, val).into_any())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reduce_and_format_ratio() {
        assert_eq!(reduce_ratio(6, 4), (3, 2));
        assert_eq!(reduce_ratio(-6, 4), (-3, 2));
        assert_eq!(reduce_ratio(6, -4), (-3, 2));
        assert_eq!(reduce_ratio(-6, -4), (3, 2));
        assert_eq!(reduce_ratio(0, 5), (0, 1));
        assert_eq!(reduce_ratio(0, -5), (0, 1));
        assert_eq!(reduce_ratio(5, 0), (5, 0));
        assert_eq!(reduce_ratio(-5, 0), (-5, 0));
        assert_eq!(reduce_ratio(0, 0), (0, 0));
        assert_eq!(format_ratio(3, 1), "3");
        assert_eq!(format_ratio(3, 2), "3/2");
        assert_eq!(format_ratio(5, 0), "5/0");
    }

    #[test]
    fn test_decode_ints_block() {
        assert_eq!(
            decode_ints_block(&[1, 0, 2, 0, 3], 2, false, true, 4).ok(),
            Some((vec![1, 2, 0, 0], Some(1)))
        );

        assert_eq!(
            decode_ints_block(&[0xFF, 0xFE], 1, true, true, 3).ok(),
            Some((vec![-1, -2, 0], None))
        );

        assert_eq!(
            decode_ints_block(&[0, 0, 0, 10, 0, 0], 4, false, false, 2).ok(),
            Some((vec![10, 0], Some(2)))
        );
    }

    #[test]
    fn test_format_lists() {
        assert_eq!(format_int_list(&[], "]"), "[]");
        assert_eq!(format_int_list(&[1, 2, 3], "]"), "[1, 2, 3]");
        assert_eq!(format_int_list(&[1, 2], ", ... ]"), "[1, 2, ... ]");
        assert_eq!(format_ratio_list(&[(1, 2), (3, 1)], "]"), "[1/2, 3]");
    }
}
