//! Select the body reader or writer and prepare response headers.

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use crate::events::Head;
use crate::headers::Fields;
use crate::names::Names;
use crate::objects::{attr, bytes, instance, number, require};
use crate::state::{Event, Role, State};
use crate::stop::{Found, Stop};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Framing {
    Length(usize),
    Chunked,
    Http10,
}

pub fn body_framing(head: &Head<'_>, method: &[u8]) -> Found<Framing> {
    if matches!(head.kind, Event::Response(204 | 304))
        || (method == b"HEAD" && matches!(head.kind, Event::Response(_)))
    {
        return Ok(Framing::Length(0));
    }
    if head.fields.chunked {
        return Ok(Framing::Chunked);
    }
    if let Some(length) = head.fields.length()? {
        return Ok(Framing::Length(length));
    }
    if head.kind == Event::Request {
        Ok(Framing::Length(0))
    } else {
        Ok(Framing::Http10)
    }
}

fn close<'py>(py: Python<'py>, fields: &mut Fields<'py>) -> Found<()> {
    let mut values: Vec<_> = fields
        .comma(b"connection")
        .filter(|v| !v.eq_ignore_ascii_case(b"keep-alive"))
        .map(<[u8]>::to_ascii_lowercase)
        .collect();
    values.push(b"close".to_vec());
    values.sort_unstable();
    values.dedup();
    fields.remove(b"connection");
    for value in values {
        fields.add(PyBytes::new(py, b"Connection"), PyBytes::new(py, &value))?;
    }
    Ok(())
}

pub fn clean(head: &mut Head<'_>, method: &[u8], peer: Option<&[u8]>, keep: bool) -> Found<()> {
    let py = head.version.py();
    let mut need_close = false;
    if !matches!(body_framing(head, b"GET")?, Framing::Length(_)) {
        head.fields.remove(b"content-length");
        head.fields.remove(b"transfer-encoding");
        if peer.is_none_or(|v| v < b"1.1".as_slice()) {
            need_close = method != b"HEAD";
        } else {
            head.fields.add(
                PyBytes::new(py, b"Transfer-Encoding"),
                PyBytes::new(py, b"chunked"),
            )?;
        }
    }
    if !keep || need_close {
        close(py, &mut head.fields)?;
    }
    Ok(())
}

fn function(n: &Names, role: Role, state: State, read: bool) -> Option<&Py<PyAny>> {
    match (role, state, read) {
        (Role::Client, State::Idle, true) => Some(&n.read_request),
        (Role::Client, State::Idle, false) => Some(&n.write_request),
        (Role::Server, State::Idle | State::SendResponse, true) => Some(&n.read_response),
        (Role::Server, State::Idle | State::SendResponse, false) => Some(&n.write_response),
        (_, State::Done | State::MustClose | State::Closed, true) => Some(&n.expect_nothing),
        _ => None,
    }
}

pub fn io<'py>(
    py: Python<'py>,
    n: &Names,
    role: Role,
    state: State,
    read: bool,
    framing: Option<Framing>,
) -> Found<Bound<'py, PyAny>> {
    let table = if read { &n.readers } else { &n.writers };
    let table = table
        .bind(py)
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    if state != State::Body {
        let saved = function(n, role, state, read);
        let entry = table.get_item((n.role(role), n.sentinel(state)))?;
        let obj = entry.unwrap_or_else(|| py.None().into_bound(py));
        require(saved.map_or_else(|| obj.is_none(), |f| obj.is(f)))?;
        return Ok(obj);
    }
    let frames = table.get_item(&n.send_body)?.ok_or(Stop::NotMine)?;
    let frames = frames.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
    let (key, class, length) = match framing.ok_or(Stop::NotMine)? {
        Framing::Length(size) => (
            pyo3::intern!(py, "content-length"),
            if read {
                &n.content_length_reader
            } else {
                &n.content_length_writer
            },
            Some(size),
        ),
        Framing::Chunked => (
            pyo3::intern!(py, "chunked"),
            if read {
                &n.chunked_reader
            } else {
                &n.chunked_writer
            },
            None,
        ),
        Framing::Http10 => (
            pyo3::intern!(py, "http/1.0"),
            if read {
                &n.http10_reader
            } else {
                &n.http10_writer
            },
            None,
        ),
    };
    require(frames.get_item(key)?.is_some_and(|value| value.is(class)))?;
    match length {
        Some(size) => Ok(class.bind(py).call1((size,))?),
        None => Ok(class.bind(py).call0()?),
    }
}

pub fn check(n: &Names, obj: &Bound<'_, PyAny>, role: Role, state: State, read: bool) -> Found<()> {
    if state != State::Body {
        return require(
            function(n, role, state, read).map_or_else(|| obj.is_none(), |f| obj.is(f)),
        );
    }
    let class = obj.get_type();
    if read && class.is(&n.content_length_reader) {
        instance(obj, &n.content_length_reader, 2)?;
        require(number(&attr!(obj, "_remaining"))? <= number(&attr!(obj, "_length"))?)
    } else if read && class.is(&n.chunked_reader) {
        instance(obj, &n.chunked_reader, 3)?;
        number(&attr!(obj, "_bytes_in_chunk"))?;
        crate::objects::boolean(&attr!(obj, "_reading_trailer"))?;
        let discard = bytes(&attr!(obj, "_bytes_to_discard"))?;
        require(matches!(discard.as_bytes(), b"" | b"\r\n" | b"\n"))
    } else if read {
        instance(obj, &n.http10_reader, 0)
    } else if class.is(&n.content_length_writer) {
        instance(obj, &n.content_length_writer, 1)?;
        number(&attr!(obj, "_length"))?;
        Ok(())
    } else if class.is(&n.chunked_writer) {
        instance(obj, &n.chunked_writer, 0)
    } else {
        instance(obj, &n.http10_writer, 0)
    }
}
