//! Line boundaries for Python source. Only CR and LF split a line.

use crate::stop::{Found, Stop, Watch};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PyString};
use std::borrow::Cow;

/// The contents of an exact `str` without lone surrogates.
pub(crate) fn text<'a>(obj: &'a Bound<'_, PyAny>) -> Found<Cow<'a, str>> {
    obj.cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?
        .to_cow()
        .map_err(|_| Stop::NotMine)
}

fn split(s: &str, keep: bool) -> Found<Vec<&str>> {
    let mut watch = Watch::default();
    let mut parts = Vec::new();
    if !s.contains('\r') {
        for line in s.split_inclusive('\n') {
            watch.step()?;
            parts.push(if keep {
                line
            } else {
                line.strip_suffix('\n').unwrap_or(line)
            });
        }
        if s.is_empty() || s.ends_with('\n') {
            parts.push("");
        }
        return Ok(parts);
    }
    let mut base = 0;
    let mut bytes = s.bytes().enumerate().peekable();
    while let Some((i, b)) = bytes.next() {
        watch.step()?;
        if b == b'\r' || b == b'\n' {
            let crlf = b == b'\r' && bytes.next_if(|(_, next)| *next == b'\n').is_some();
            let end = i.saturating_add(if crlf { 2 } else { 1 });
            parts.push(
                s.get(base..if keep { end } else { i })
                    .ok_or(Stop::NotMine)?,
            );
            base = end;
        }
    }
    parts.push(s.get(base..).ok_or(Stop::NotMine)?);
    Ok(parts)
}

pub(crate) fn run<'py>(
    value: &Bound<'py, PyAny>,
    keep: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyList>> {
    let py = value.py();
    let s = text(value)?;
    let keep = keep
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    if s.len() < 256 && !s.contains(['\n', '\r']) {
        return Ok(PyList::new(py, [value])?);
    }
    let parts = if s.len() >= 8192 {
        py.detach(|| split(&s, keep))?
    } else {
        split(&s, keep)?
    };
    if parts.len() == 1 {
        return Ok(PyList::new(py, [value])?);
    }
    Ok(PyList::new(py, parts)?)
}
