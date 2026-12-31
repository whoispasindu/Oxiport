//! Reading, validating, and writing Python parser state attributes.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyString};

use crate::event::{Marks, QueryState};
use crate::machine::{MultipartInput, MultipartOutput};
pub use crate::refs::Refs;
use crate::stop::{Found, Stop};

/// Checks that an instance's `__dict__` does not shadow any listed attribute.
pub fn check_no_overrides(obj: &Bound<'_, PyAny>, names: &[&str]) -> Found<()> {
    let py = obj.py();
    let dict = obj
        .getattr(pyo3::intern!(py, "__dict__"))?
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    for &name in names {
        if dict.contains(PyString::intern(py, name))? {
            return Err(Stop::NotMine);
        }
    }
    Ok(())
}

/// Reads an exact Python `int` (not `bool`) fitting into `i64`.
pub fn read_exact_i64(obj: &Bound<'_, PyAny>) -> Found<i64> {
    obj.cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<i64>()
        .map_err(|_| Stop::NotMine)
}

/// Validates an exact `int` length in `0..=max_len`.
pub fn read_exact_length(obj: &Bound<'_, PyAny>, max_len: usize) -> Found<usize> {
    let val = obj
        .cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<usize>()
        .map_err(|_| Stop::NotMine)?;
    if val > max_len {
        return Err(Stop::NotMine);
    }
    Ok(val)
}

/// Compares `value > limit` for exact `int` or `float` limits, declining other types.
pub fn exceeds_limit(py: Python<'_>, value: usize, limit: &Bound<'_, PyAny>) -> Found<bool> {
    if let Ok(fl) = limit.cast_exact::<PyFloat>() {
        let f = fl.value();
        if f.is_infinite() && f.is_sign_positive() {
            return Ok(false);
        }
        return Ok(PyInt::new(py, value).gt(limit)?);
    }
    if let Ok(iv) = limit.cast_exact::<PyInt>() {
        if let Ok(lim) = iv.extract::<i64>() {
            let v = i64::try_from(value).map_err(|_| Stop::NotMine)?;
            return Ok(v > lim);
        }
        return Ok(PyInt::new(py, value).gt(limit)?);
    }
    Err(Stop::NotMine)
}

/// Reads and validates a `MultipartParser` instance before Phase 1.
pub fn read_multipart_parser<'py>(
    parser: &Bound<'py, PyAny>,
    refs: &Refs,
    extra_forbidden: &[&str],
) -> Found<(MultipartInput, Bound<'py, PyBytes>, Bound<'py, PyDict>)> {
    if !parser.get_type().is(&refs.multipart_parser) {
        return Err(Stop::NotMine);
    }
    check_no_overrides(parser, &["callback", "_internal_write"])?;
    if !extra_forbidden.is_empty() {
        check_no_overrides(parser, extra_forbidden)?;
    }
    let py = parser.py();
    let state = refs.decode_multipart_state(&parser.getattr(pyo3::intern!(py, "state"))?)?;
    let index = usize::try_from(read_exact_i64(
        &parser.getattr(pyo3::intern!(py, "index"))?,
    )?)
    .map_err(|_| Stop::NotMine)?;
    let flags = read_exact_i64(&parser.getattr(pyo3::intern!(py, "flags"))?)?;
    let header_count =
        read_exact_i64(&parser.getattr(pyo3::intern!(py, "_current_header_count"))?)?;
    let header_size = read_exact_i64(&parser.getattr(pyo3::intern!(py, "_current_header_size"))?)?;
    let max_header_count = read_exact_i64(&parser.getattr(pyo3::intern!(py, "max_header_count"))?)?;
    let max_header_size = read_exact_i64(&parser.getattr(pyo3::intern!(py, "max_header_size"))?)?;
    let boundary = read_boundary(parser)?;
    let marks_dict = parser
        .getattr(pyo3::intern!(py, "marks"))?
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    let marks = read_marks(&marks_dict, refs)?;
    Ok((
        MultipartInput {
            state,
            index,
            flags,
            header_count,
            header_size,
            max_header_count,
            max_header_size,
            marks,
        },
        boundary,
        marks_dict,
    ))
}

fn read_boundary<'py>(parser: &Bound<'py, PyAny>) -> Found<Bound<'py, PyBytes>> {
    let py = parser.py();
    let boundary = parser
        .getattr(pyo3::intern!(py, "boundary"))?
        .cast_into_exact::<PyBytes>()
        .map_err(|_| Stop::NotMine)?;
    let b = boundary.as_bytes();
    if !b.starts_with(b"\r\n--")
        || memchr::memchr2(b'\r', b'\n', b.get(2..).unwrap_or_default()).is_some()
    {
        return Err(Stop::NotMine);
    }
    Ok(boundary)
}

fn read_marks(marks_dict: &Bound<'_, PyDict>, refs: &Refs) -> Found<Marks> {
    let [hf_k, hv_k, pd_k] = &refs.mark_keys;
    let read_opt = |key: &Py<PyString>| -> Found<Option<i64>> {
        match marks_dict.get_item(key)? {
            Some(v) => Ok(Some(read_exact_i64(&v)?)),
            None => Ok(None),
        }
    };
    Ok(Marks {
        header_field: read_opt(hf_k)?,
        header_value: read_opt(hv_k)?,
        part_data: read_opt(pd_k)?,
    })
}

/// Writes updated multipart state back to `parser` after Phase 2 succeeds.
pub fn write_multipart_parser(
    parser: &Bound<'_, PyAny>,
    refs: &Refs,
    out: &MultipartOutput,
) -> Found<()> {
    let py = parser.py();
    let state_obj = refs.multipart_state_obj(out.state)?;
    parser.setattr(pyo3::intern!(py, "state"), state_obj)?;
    parser.setattr(pyo3::intern!(py, "index"), out.index)?;
    parser.setattr(pyo3::intern!(py, "flags"), out.flags)?;
    parser.setattr(pyo3::intern!(py, "_current_header_count"), out.header_count)?;
    parser.setattr(pyo3::intern!(py, "_current_header_size"), out.header_size)?;
    Ok(())
}

/// Reads and validates a `QuerystringParser` instance before Phase 1.
pub fn read_query_parser(
    parser: &Bound<'_, PyAny>,
    refs: &Refs,
    extra_forbidden: &[&str],
) -> Found<(QueryState, bool, bool)> {
    if !parser.get_type().is(&refs.querystring_parser) {
        return Err(Stop::NotMine);
    }
    check_no_overrides(parser, &["callback", "_internal_write"])?;
    if !extra_forbidden.is_empty() {
        check_no_overrides(parser, extra_forbidden)?;
    }
    let py = parser.py();
    let state = refs.decode_query_state(&parser.getattr(pyo3::intern!(py, "state"))?)?;
    let found_sep = parser
        .getattr(pyo3::intern!(py, "_found_sep"))?
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    let strict = parser
        .getattr(pyo3::intern!(py, "strict_parsing"))?
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    Ok((state, found_sep, strict))
}

/// Writes updated querystring state back to `parser` after Phase 2 succeeds.
pub fn write_query_parser(
    parser: &Bound<'_, PyAny>,
    refs: &Refs,
    state: QueryState,
    found_sep: bool,
) -> PyResult<()> {
    let py = parser.py();
    parser.setattr(pyo3::intern!(py, "state"), refs.query_state_obj(state))?;
    parser.setattr(pyo3::intern!(py, "_found_sep"), found_sep)?;
    Ok(())
}
