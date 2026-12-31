//! Construct h11 events without changing the frozen dataclass API.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::headers::Fields;
use crate::names::Names;
use crate::objects::{boolean, field, number, request_line, require, slots};
use crate::state::Event;
use crate::stop::{Found, Stop};

#[derive(Debug)]
pub struct Head<'py> {
    pub kind: Event,
    pub version: Bound<'py, PyBytes>,
    pub method: Option<Bound<'py, PyBytes>>,
    pub fields: Fields<'py>,
}

fn headers<'py>(
    n: &Names,
    input: &Bound<'py, PyAny>,
    parsed: bool,
    version: Option<&[u8]>,
) -> Found<Bound<'py, PyAny>> {
    if input.get_type().is(&n.headers) {
        let fields = Fields::existing(n, input)?;
        if let Some(http) = version {
            fields.host(http)?;
        }
        return Ok(input.clone());
    }
    let fields = Fields::normalize(input, parsed)?;
    if let Some(http) = version {
        fields.host(http)?;
    }
    fields.object(input.py(), n)
}

pub fn request(
    n: &Names,
    event: &Bound<'_, PyAny>,
    method: &Bound<'_, PyAny>,
    input: &Bound<'_, PyAny>,
    target: &Bound<'_, PyAny>,
    version: &Bound<'_, PyAny>,
    parsed: &Bound<'_, PyAny>,
) -> Found<bool> {
    require(event.get_type().is(&n.request))?;
    let parsed = boolean(parsed)?;
    let method = field(method, parsed)?;
    let target = field(target, parsed)?;
    let version = field(version, parsed)?;
    request_line(event.py(), method.as_bytes(), target.as_bytes())?;
    let fields = headers(n, input, parsed, Some(version.as_bytes()))?;
    slots!(n, event, "headers" => fields, "method" => method,
        "target" => target, "http_version" => version);
    Ok(true)
}

pub fn status(n: &Names, event: &Bound<'_, PyAny>, code: &Bound<'_, PyAny>) -> Found<Event> {
    let number = u16::try_from(number(code)?).map_err(|_| Stop::NotMine)?;
    match number {
        100..=199 if event.get_type().is(&n.informational_response) => {
            Ok(Event::Information(number))
        }
        200..=999 if event.get_type().is(&n.response) => Ok(Event::Response(number)),
        _ => Err(Stop::NotMine),
    }
}

pub fn response(
    n: &Names,
    event: &Bound<'_, PyAny>,
    input: &Bound<'_, PyAny>,
    code: &Bound<'_, PyAny>,
    version: &Bound<'_, PyAny>,
    reason: &Bound<'_, PyAny>,
    parsed: &Bound<'_, PyAny>,
) -> Found<bool> {
    status(n, event, code)?;
    let parsed = boolean(parsed)?;
    let reason = field(reason, parsed)?;
    let version = field(version, parsed)?;
    let fields = headers(n, input, parsed, None)?;
    slots!(n, event, "headers" => fields, "reason" => reason,
        "http_version" => version, "status_code" => code);
    Ok(true)
}

pub fn parsed<'py>(
    py: Python<'py>,
    n: &Names,
    head: &Head<'py>,
    extra: &[u8],
) -> Found<Bound<'py, PyAny>> {
    let fields = head.fields.object(py, n)?;
    let new = n.new_object.bind(py);
    let event = match head.kind {
        Event::Request => {
            let method = head.method.as_ref().ok_or(Stop::NotMine)?;
            let event = new.call1((&n.request,))?;
            slots!(n, &event, "method" => method, "target" => PyBytes::new(py, extra));
            event
        }
        Event::Information(code) | Event::Response(code) => {
            let class = if code < 200 {
                &n.informational_response
            } else {
                &n.response
            };
            let event = new.call1((class,))?;
            slots!(n, &event, "status_code" => code, "reason" => PyBytes::new(py, extra));
            event
        }
        _ => return Err(Stop::NotMine),
    };
    slots!(n, &event, "headers" => fields, "http_version" => &head.version);
    Ok(event)
}

pub fn data<'py>(
    n: &Names,
    payload: &Bound<'py, PyAny>,
    start: bool,
    end: bool,
) -> Found<Bound<'py, PyAny>> {
    let event = n.new_object.bind(payload.py()).call1((&n.data,))?;
    slots!(n, &event, "data" => payload, "chunk_start" => start, "chunk_end" => end);
    Ok(event)
}

pub fn end<'py>(py: Python<'py>, n: &Names) -> Found<Bound<'py, PyAny>> {
    let headers = Fields::default().object(py, n)?;
    let event = n.new_object.bind(py).call1((&n.end_of_message,))?;
    slots!(n, &event, "headers" => headers);
    Ok(event)
}
