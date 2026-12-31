//! Phase 2 Python callback consumers for `MultipartParser` and `QuerystringParser`.

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyString};

use crate::event::{Event, LookbackKind, Name, QueryEvent, Trailer};
use crate::parser::Refs;

/// Replays multipart events into Python callbacks and `parser.marks`.
pub fn dispatch_multipart_events(
    parser: &Bound<'_, PyAny>,
    refs: &Refs,
    data: &Bound<'_, PyBytes>,
    boundary: &Bound<'_, PyBytes>,
    marks: &Bound<'_, PyDict>,
    events: &[Event],
) -> PyResult<()> {
    let py = parser.py();
    for &event in events {
        match event {
            Event::SetMark(name, value) => {
                if let Some(key) = refs.mark_key(name) {
                    marks.set_item(key, value)?;
                }
            }
            Event::PopMark(name) => {
                if let Some(key) = refs.mark_key(name)
                    && marks.contains(key)?
                {
                    marks.del_item(key)?;
                }
            }
            Event::Notify(name) => {
                if let Some(cb) = lookup_callback(py, parser, refs.mp_cb_key(name))? {
                    cb.call0()?;
                }
            }
            Event::Slice { name, start, end } => {
                if let Some(cb) = lookup_callback(py, parser, refs.mp_cb_key(name))?
                    && start != end
                {
                    cb.call1((data, start, end))?;
                }
            }
            Event::Lookback { name, kind, len } => {
                if let Some(cb) = lookup_callback(py, parser, refs.mp_cb_key(name))?
                    && len != 0
                {
                    let buf = build_lookback(py, boundary, kind);
                    cb.call1((buf, 0usize, len))?;
                }
            }
            Event::Partial {
                trailer,
                start,
                end,
            } => {
                if let Some(cb) = lookup_callback(py, parser, refs.mp_cb_key(Name::PartData))?
                    && start != end
                {
                    let buf = build_partial(py, boundary, trailer);
                    cb.call1((buf, start, end))?;
                }
            }
        }
    }
    Ok(())
}

fn lookup_callback<'py>(
    py: Python<'py>,
    parser: &Bound<'py, PyAny>,
    key: &Py<PyString>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let callbacks = parser.getattr(pyo3::intern!(py, "callbacks"))?;
    let found = if let Ok(dict) = callbacks.cast_exact::<PyDict>() {
        dict.get_item(key)?
    } else {
        Some(callbacks.call_method1(pyo3::intern!(py, "get"), (key,))?)
    };
    Ok(found.filter(|cb| !cb.is_none()))
}

fn build_lookback<'py>(
    py: Python<'py>,
    boundary: &Bound<'py, PyBytes>,
    kind: LookbackKind,
) -> Bound<'py, PyBytes> {
    let suffix: &[u8] = match kind {
        LookbackKind::Boundary => return boundary.clone(),
        LookbackKind::PartBoundary => b"\r\n",
        LookbackKind::LastBoundary => b"--\r\n",
    };
    let b = boundary.as_bytes();
    let mut joined = Vec::with_capacity(b.len() + suffix.len());
    joined.extend_from_slice(b);
    joined.extend_from_slice(suffix);
    PyBytes::new(py, &joined)
}

fn build_partial<'py>(
    py: Python<'py>,
    boundary: &Bound<'py, PyBytes>,
    trailer: Trailer,
) -> Bound<'py, PyBytes> {
    let byte = match trailer {
        Trailer::None => return boundary.clone(),
        Trailer::Cr => b'\r',
        Trailer::Hyphen => b'-',
    };
    let b = boundary.as_bytes();
    let mut joined = Vec::with_capacity(b.len() + 1);
    joined.extend_from_slice(b);
    joined.push(byte);
    PyBytes::new(py, &joined)
}

/// The four querystring callbacks resolved once at the start of `_internal_write`.
pub struct QueryCallbacks<'py> {
    pub on_field_start: Option<Bound<'py, PyAny>>,
    pub on_field_name: Option<Bound<'py, PyAny>>,
    pub on_field_data: Option<Bound<'py, PyAny>>,
    pub on_field_end: Option<Bound<'py, PyAny>>,
}

/// Looks up the four querystring callbacks once from `parser.callbacks`.
pub fn lookup_query_callbacks<'py>(
    parser: &Bound<'py, PyAny>,
    refs: &Refs,
) -> PyResult<QueryCallbacks<'py>> {
    let py = parser.py();
    let callbacks = parser.getattr(pyo3::intern!(py, "callbacks"))?;
    let [k_start, k_name, k_data, k_end] = &refs.qs_cb_keys;
    let get = |key: &Py<PyString>| -> PyResult<Option<Bound<'py, PyAny>>> {
        let found = if let Ok(dict) = callbacks.cast_exact::<PyDict>() {
            dict.get_item(key)?
        } else {
            Some(callbacks.call_method1(pyo3::intern!(py, "get"), (key,))?)
        };
        Ok(found.filter(|cb| !cb.is_none()))
    };
    Ok(QueryCallbacks {
        on_field_start: get(k_start)?,
        on_field_name: get(k_name)?,
        on_field_data: get(k_data)?,
        on_field_end: get(k_end)?,
    })
}

/// Replays querystring events into the resolved Python callbacks.
pub fn dispatch_query_events(
    cbs: &QueryCallbacks<'_>,
    data: &Bound<'_, PyBytes>,
    events: &[QueryEvent],
) -> PyResult<()> {
    for &event in events {
        match event {
            QueryEvent::FieldStart => {
                if let Some(cb) = &cbs.on_field_start {
                    cb.call0()?;
                }
            }
            QueryEvent::FieldName(start, end) => {
                if let Some(cb) = &cbs.on_field_name {
                    cb.call1((data, start, end))?;
                }
            }
            QueryEvent::FieldData(start, end) => {
                if let Some(cb) = &cbs.on_field_data {
                    cb.call1((data, start, end))?;
                }
            }
            QueryEvent::FieldEnd => {
                if let Some(cb) = &cbs.on_field_end {
                    cb.call0()?;
                }
            }
        }
    }
    Ok(())
}
