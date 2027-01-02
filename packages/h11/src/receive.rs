//! Parse the next incoming event, leaving incomplete headers for Python.

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyMemoryView};

use crate::connection::Connection;
use crate::events::{self, Head};
use crate::guard::Guard;
use crate::headers::Fields;
use crate::objects::{bytes, require};
use crate::state::{Event, Role, State};
use crate::stop::{Found, Stop, Watch};
use crate::{body, grammar, names::Names};

const SHORT_HEAD: usize = 4096;
const LONG_HEAD: usize = 65_536;

pub fn next<'py>(n: &Names, obj: &Bound<'py, PyAny>, head: &Guard) -> Found<Bound<'py, PyAny>> {
    let c = Connection::load(n, obj)?;
    let py = obj.py();
    require(!c.closed)?;
    let peer = c.ours.peer();
    let state = c.machine.state(peer);
    let empty = c.data.is_empty();
    if (state == State::Done && !empty) || matches!(state, State::MightSwitch | State::Switched) {
        return Ok(n.paused.bind(py).clone());
    }
    if empty
        && matches!(
            state,
            State::Idle | State::SendResponse | State::Done | State::MustClose
        )
    {
        if matches!(state, State::Idle | State::SendResponse) {
            c.consume(0, c.line, 0)?;
        }
        return Ok(n.need_data.bind(py).clone());
    }
    match state {
        State::Body => body::read(&c),
        State::Idle | State::SendResponse => read_head(&c, peer, head),
        _ => Err(Stop::NotMine),
    }
}

/// Copy at most `limit` bytes from the start of the receive buffer.
pub fn prefix<'py>(c: &Connection<'_, 'py>, limit: usize) -> Found<Bound<'py, PyBytes>> {
    let py = c.obj.py();
    if c.data.len() <= limit {
        return bytes(&py.get_type::<PyBytes>().call1((&c.data,))?);
    }
    let view = py.get_type::<PyMemoryView>().call1((&c.data,))?;
    let part = view.get_item(c.slice(0, limit)?)?;
    bytes(&part.call_method0(pyo3::intern!(py, "tobytes"))?)
}

/// Find the end of the header lines, first in a short part of a long buffer.
fn head_block<'py>(c: &Connection<'_, 'py>) -> Found<(Bound<'py, PyBytes>, usize, usize)> {
    for limit in [SHORT_HEAD, LONG_HEAD] {
        let block = prefix(c, limit)?;
        if let Some((last, used)) = grammar::block(block.as_bytes(), c.multi) {
            return Ok((block, last, used));
        }
        if c.data.len() <= limit {
            break;
        }
    }
    Err(Stop::NotMine)
}

fn read_head<'py>(c: &Connection<'_, 'py>, peer: Role, guard: &Guard) -> Found<Bound<'py, PyAny>> {
    let py = c.obj.py();
    let (block, last, used) = head_block(c)?;
    guard.check(py)?;
    let input = block.as_bytes();
    let lines = input.get(..last).ok_or(Stop::NotMine)?;
    let mut lines = lines
        .split(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line));
    let first = lines.next().ok_or(Stop::NotMine)?;
    let (kind, method, extra, version) = match peer {
        Role::Client => {
            let (method, target, version) = grammar::request(first).ok_or(Stop::NotMine)?;
            (
                Event::Request,
                Some(PyBytes::new(py, method)),
                target,
                version,
            )
        }
        Role::Server => {
            let (code, reason, version) = grammar::response(first).ok_or(Stop::NotMine)?;
            let kind = if code < 200 {
                Event::Information(code)
            } else {
                Event::Response(code)
            };
            (kind, None, reason, version)
        }
    };
    let mut fields = Fields::default();
    let mut watch = Watch::default();
    for line in lines {
        watch.step()?;
        let (name, value) = grammar::header(line).ok_or(Stop::NotMine)?;
        fields.add(PyBytes::new(py, name), PyBytes::new(py, value))?;
    }
    if peer == Role::Client {
        fields.host(version)?;
    }
    let head = Head {
        kind,
        method,
        version: PyBytes::new(py, version),
        fields,
    };
    let event = events::parsed(py, c.n, &head, extra)?;
    let changes = c.plan(peer, kind, Some(&head))?;
    c.consume(used, 0, 0)?;
    c.apply(changes)?;
    Ok(event)
}
