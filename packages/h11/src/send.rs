//! Encode an entire outgoing event before committing its transition.

use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyBytes};

use crate::connection::Connection;
use crate::events::{self, Head};
use crate::framing;
use crate::guard::Guard;
use crate::headers::Fields;
use crate::names::Names;
use crate::objects::{attr, boolean, bytes, number, request_line, require};
use crate::state::Event;
use crate::stop::{Found, Stop};

fn kind(n: &Names, event: &Bound<'_, PyAny>) -> Found<Event> {
    let class = event.get_type();
    if class.is(&n.request) {
        Ok(Event::Request)
    } else if class.is(&n.response) || class.is(&n.informational_response) {
        events::status(n, event, &attr!(event, "status_code"))
    } else if class.is(&n.data) {
        Ok(Event::Data)
    } else if class.is(&n.end_of_message) {
        Ok(Event::End)
    } else if class.is(&n.connection_closed) {
        Ok(Event::Close)
    } else {
        Err(Stop::NotMine)
    }
}

pub fn encode<'py>(
    n: &Names,
    obj: &Bound<'py, PyAny>,
    event: &Bound<'py, PyAny>,
    guard: &Guard,
) -> Found<Bound<'py, PyAny>> {
    let kind = kind(n, event)?;
    let c = Connection::load(n, obj)?;
    match kind {
        Event::Close => Err(Stop::NotMine),
        Event::Data => data(&c, event),
        Event::End => end(&c, event),
        _ => {
            guard.check(event.py())?;
            head(&c, event, kind)
        }
    }
}

fn head<'py>(
    c: &Connection<'_, 'py>,
    event: &Bound<'py, PyAny>,
    kind: Event,
) -> Found<Bound<'py, PyAny>> {
    let py = event.py();
    let version = bytes(&attr!(event, "http_version"))?;
    require(version.as_bytes() == b"1.1")?;
    let fields = Fields::existing(c.n, &attr!(event, "headers"))?;
    let mut head = Head {
        kind,
        version,
        fields,
        method: None,
    };
    let mut out = Vec::new();
    match kind {
        Event::Request => {
            let method = bytes(&attr!(event, "method"))?;
            let target = bytes(&attr!(event, "target"))?;
            request_line(py, method.as_bytes(), target.as_bytes())?;
            head.fields.host(b"1.1")?;
            out.extend_from_slice(method.as_bytes());
            out.push(b' ');
            out.extend_from_slice(target.as_bytes());
            out.extend_from_slice(b" HTTP/1.1\r\n");
            head.method = Some(method);
        }
        Event::Response(code) | Event::Information(code) => {
            if code >= 200 {
                let peer = c.version.as_ref().map(|v| v.as_bytes());
                framing::clean(&mut head, c.method(), peer, c.machine.keep_alive)?;
            }
            let reason = bytes(&attr!(event, "reason"))?;
            out.extend_from_slice(format!("HTTP/1.1 {code} ").as_bytes());
            out.extend_from_slice(reason.as_bytes());
            out.extend_from_slice(b"\r\n");
        }
        _ => return Err(Stop::NotMine),
    }
    head.fields.write(&mut out)?;
    let changes = c.plan(c.ours, kind, Some(&head))?;
    let result = PyBytes::new(py, &out).into_any();
    c.apply(changes)?;
    Ok(result)
}

fn data<'py>(c: &Connection<'_, 'py>, event: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
    let py = event.py();
    boolean(&attr!(event, "chunk_start"))?;
    boolean(&attr!(event, "chunk_end"))?;
    let payload = attr!(event, "data");
    let data = if let Ok(array) = payload.cast_exact::<PyByteArray>() {
        bytes(&py.get_type::<PyBytes>().call1((array,))?)?
    } else {
        bytes(&payload)?
    };
    let size = data.as_bytes().len();
    let changes = c.plan(c.ours, Event::Data, None)?;
    let class = c.writer.get_type();
    let mut length = None;
    let result = if class.is(&c.n.content_length_writer) {
        let left = number(&attr!(c.writer, "_length"))?;
        length = Some(left.checked_sub(size).ok_or(Stop::NotMine)?);
        data
    } else if class.is(&c.n.chunked_writer) && size != 0 {
        let header = format!("{size:x}\r\n");
        let tail = PyBytes::new(py, b"\r\n");
        let parts = (PyBytes::new(py, header.as_bytes()), data, tail);
        let joined = PyBytes::new(py, b"").call_method1(pyo3::intern!(py, "join"), (parts,))?;
        bytes(&joined)?
    } else {
        data
    };
    c.apply(changes)?;
    if let Some(left) = length {
        c.writer.setattr(pyo3::intern!(py, "_length"), left)?;
    }
    Ok(result.into_any())
}

fn end<'py>(c: &Connection<'_, 'py>, event: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
    let fields = Fields::existing(c.n, &attr!(event, "headers"))?;
    let changes = c.plan(c.ours, Event::End, None)?;
    let class = c.writer.get_type();
    let mut out = Vec::new();
    if class.is(&c.n.chunked_writer) {
        out.extend_from_slice(b"0\r\n");
        fields.write(&mut out)?;
    } else {
        require(fields.is_empty())?;
        if class.is(&c.n.content_length_writer) {
            require(number(&attr!(c.writer, "_length"))? == 0)?;
        }
    }
    let result = PyBytes::new(event.py(), &out).into_any();
    c.apply(changes)?;
    Ok(result)
}
