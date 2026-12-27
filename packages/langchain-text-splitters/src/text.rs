//! Reads Python texts.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::stop::{Found, Stop};

/// From how many characters on Python must not keep the text a second time, as UTF-8.
const BIG: usize = 1000;

/// The text of a `str`. One with half of a surrogate pair is not for Rust.
pub fn read<'a>(string: &'a Bound<'_, PyString>) -> Found<Cow<'a, str>> {
    if string.len()? < BIG {
        return string.to_cow().map_err(|_| Stop::NotMine);
    }
    read_owned(string).map(Cow::Owned)
}

/// The same as `read`, but for use without Python.
pub fn read_owned(string: &Bound<'_, PyString>) -> Found<String> {
    let bytes = string.encode_utf8().map_err(|_| Stop::NotMine)?;
    let text = std::str::from_utf8(bytes.as_bytes()).map_err(|_| Stop::NotMine)?;
    Ok(text.to_owned())
}
