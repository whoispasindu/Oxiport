//! Markdown header and syntax text splitters.

pub mod headers;
pub mod syntax;

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyString};

use crate::stop::{Found, Stop};

/// How many items are processed between Ctrl+C checks when building Python objects.
pub const SIGNALS: usize = 1024;

/// Reads an exact Python string without lone surrogates.
pub fn read_str(obj: &Bound<'_, PyAny>) -> Found<String> {
    Ok(obj
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?
        .to_cow()
        .map_err(|_| Stop::NotMine)?
        .into_owned())
}

/// Reads an exact `bool` attribute from `me`.
pub fn read_bool(me: &Bound<'_, PyAny>, name: &Bound<'_, PyString>) -> Found<bool> {
    let Ok(obj) = me.getattr(name) else {
        return Err(Stop::NotMine);
    };
    Ok(obj
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true())
}

/// Precomputed `str.isprintable` lookup table for non-ASCII characters in one text.
pub struct Printable {
    non_ascii: HashMap<char, bool>,
}

impl Printable {
    /// Queries Python's `str.isprintable` once for each distinct non-ASCII character in `text`.
    pub fn build(py: Python<'_>, text: &str) -> Found<Self> {
        let mut non_ascii = HashMap::new();
        if text.is_ascii() {
            return Ok(Self { non_ascii });
        }
        let method = pyo3::intern!(py, "isprintable");
        let mut buf = [0u8; 4];
        let mut count = 0usize;
        for ch in text.chars() {
            if ch.is_ascii() {
                continue;
            }
            if let Entry::Vacant(slot) = non_ascii.entry(ch) {
                count += 1;
                if count.is_multiple_of(SIGNALS) {
                    py.check_signals()?;
                }
                let s = PyString::new(py, ch.encode_utf8(&mut buf));
                slot.insert(s.call_method0(method)?.is_truthy()?);
            }
        }
        Ok(Self { non_ascii })
    }

    /// Whether `ch` is printable in the active Python version.
    pub fn is_printable(&self, ch: char) -> bool {
        if ch.is_ascii() {
            matches!(ch, ' '..='~')
        } else {
            self.non_ascii.get(&ch).copied().unwrap_or(false)
        }
    }
}
