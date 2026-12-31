//! Read a connection snapshot and stage its changed attributes.

use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyBytes, PyDict, PySet, PySlice};

use crate::checks;
use crate::events::Head;
use crate::framing;
use crate::names::Names;
use crate::objects::{attr, boolean, bytes, instance, number, require};
use crate::state::{Event, Machine, Role};
use crate::stop::{Found, Stop};

#[derive(Debug)]
pub struct Connection<'a, 'py> {
    pub n: &'a Names,
    pub obj: &'a Bound<'py, PyAny>,
    cstate: Bound<'py, PyAny>,
    states: Bound<'py, PyDict>,
    pub machine: Machine,
    pub ours: Role,
    pub method: Option<Bound<'py, PyBytes>>,
    pub version: Option<Bound<'py, PyBytes>>,
    pub reader: Bound<'py, PyAny>,
    pub writer: Bound<'py, PyAny>,
    pub buffer: Bound<'py, PyAny>,
    pub data: Bound<'py, PyByteArray>,
    pub closed: bool,
    pub limit: usize,
    pub line: usize,
    pub multi: usize,
}

#[derive(Debug)]
pub struct Changes<'py> {
    machine: Machine,
    reader: Option<Bound<'py, PyAny>>,
    writer: Option<Bound<'py, PyAny>>,
    method: Option<Bound<'py, PyBytes>>,
    version: Option<Bound<'py, PyBytes>>,
    proposals: Option<Bound<'py, PySet>>,
}

fn optional(value: Bound<'_, PyAny>) -> Found<Option<Bound<'_, PyBytes>>> {
    if value.is_none() {
        Ok(None)
    } else {
        bytes(&value).map(Some)
    }
}

fn snapshot<'py>(
    n: &Names,
    obj: &Bound<'py, PyAny>,
    cstate: &Bound<'py, PyAny>,
) -> Found<(Machine, Bound<'py, PyDict>)> {
    instance(cstate, &n.connection_state, 3)?;
    let states = attr!(cstate, "states")
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    require(states.len() == 2)?;
    let mut client = None;
    let mut server = None;
    for (role, state) in states.iter() {
        if role.is(&n.client) {
            client = Some(n.state(&state)?);
        } else if role.is(&n.server) {
            server = Some(n.state(&state)?);
        }
    }
    let pending = attr!(cstate, "pending_switch_proposals");
    let set = pending.cast_exact::<PySet>().map_err(|_| Stop::NotMine)?;
    let mut machine = Machine {
        client: client.ok_or(Stop::NotMine)?,
        server: server.ok_or(Stop::NotMine)?,
        keep_alive: boolean(&attr!(cstate, "keep_alive"))?,
        waiting: boolean(&attr!(obj, "client_is_waiting_for_100_continue"))?,
        connect: false,
        upgrade: false,
    };
    for proposal in set.iter() {
        if proposal.is(&n.switch_connect) {
            machine.connect = true;
        } else if proposal.is(&n.switch_upgrade) {
            machine.upgrade = true;
        } else {
            return Err(Stop::NotMine);
        }
    }
    Ok((machine, states))
}

impl<'a, 'py> Connection<'a, 'py> {
    pub fn load(n: &'a Names, obj: &'a Bound<'py, PyAny>) -> Found<Self> {
        instance(obj, &n.connection, 11)?;
        let role = attr!(obj, "our_role");
        let ours = if role.is(&n.client) {
            Role::Client
        } else {
            Role::Server
        };
        require(role.is(n.role(ours)) && attr!(obj, "their_role").is(n.role(ours.peer())))?;
        let cstate = attr!(obj, "_cstate");
        let (machine, states) = snapshot(n, obj, &cstate)?;
        let buffer = attr!(obj, "_receive_buffer");
        instance(&buffer, &n.receive_buffer, 3)?;
        let data = attr!(buffer, "_data")
            .cast_into_exact::<PyByteArray>()
            .map_err(|_| Stop::NotMine)?;
        let reader = attr!(obj, "_reader");
        let writer = attr!(obj, "_writer");
        framing::check(n, &reader, ours.peer(), machine.state(ours.peer()), true)?;
        framing::check(n, &writer, ours, machine.state(ours), false)?;
        Ok(Self {
            n,
            obj,
            cstate,
            states,
            machine,
            ours,
            method: optional(attr!(obj, "_request_method"))?,
            version: optional(attr!(obj, "their_http_version"))?,
            closed: boolean(&attr!(obj, "_receive_buffer_closed"))?,
            limit: number(&attr!(obj, "_max_incomplete_event_size"))?,
            line: number(&attr!(buffer, "_next_line_search"))?,
            multi: number(&attr!(buffer, "_multiple_lines_search"))?,
            reader,
            writer,
            buffer,
            data,
        })
    }

    pub fn method(&self) -> &[u8] {
        self.method
            .as_ref()
            .map_or(b"".as_slice(), |m| m.as_bytes())
    }

    pub fn plan(&self, role: Role, event: Event, head: Option<&Head<'py>>) -> Found<Changes<'py>> {
        let py = self.obj.py();
        let mut machine = self.machine;
        require(!machine.connect && !machine.upgrade && self.method() != b"CONNECT")?;
        let mut keep = true;
        let mut expect = false;
        let method = head.and_then(|h| h.method.clone());
        let mut version = None;
        let mut frame = None;
        if let Some(head) = head {
            let modern = head.version.as_bytes() >= b"1.1".as_slice();
            keep = modern && !head.fields.contains(b"connection", b"close");
            if event == Event::Request {
                require(method.as_ref().is_some_and(|v| v.as_bytes() != b"CONNECT"))?;
                require(head.fields.comma(b"upgrade").next().is_none())?;
                expect = modern && head.fields.contains(b"expect", b"100-continue");
            }
            if role != self.ours {
                version = Some(head.version.clone());
            }
            if !matches!(event, Event::Information(_)) {
                frame = Some(framing::body_framing(head, self.method())?);
            }
        }
        machine
            .process_event(role, event, keep, expect)
            .ok_or(Stop::NotMine)?;
        checks::transition(py, self.n, self.machine, machine, role, event)?;
        let change = |side, read| {
            let state = machine.state(side);
            (state != self.machine.state(side))
                .then(|| framing::io(py, self.n, side, state, read, frame))
                .transpose()
        };
        Ok(Changes {
            machine,
            method,
            version,
            reader: change(self.ours.peer(), true)?,
            writer: change(self.ours, false)?,
            proposals: matches!(event, Event::Response(_))
                .then(|| PySet::empty(py))
                .transpose()?,
        })
    }

    pub fn apply(&self, changes: Changes<'py>) -> Found<()> {
        let py = self.obj.py();
        let next = changes.machine;
        for role in [Role::Client, Role::Server] {
            if self.machine.state(role) != next.state(role) {
                self.states
                    .set_item(self.n.role(role), self.n.sentinel(next.state(role)))?;
            }
        }
        if let Some(pending) = changes.proposals {
            self.cstate
                .setattr(pyo3::intern!(py, "pending_switch_proposals"), pending)?;
        }
        if self.machine.keep_alive != next.keep_alive {
            self.cstate
                .setattr(pyo3::intern!(py, "keep_alive"), next.keep_alive)?;
        }
        if self.machine.waiting != next.waiting {
            self.obj.setattr(
                pyo3::intern!(py, "client_is_waiting_for_100_continue"),
                next.waiting,
            )?;
        }
        if let Some(method) = changes.method {
            self.obj
                .setattr(pyo3::intern!(py, "_request_method"), method)?;
        }
        if let Some(version) = changes.version {
            self.obj
                .setattr(pyo3::intern!(py, "their_http_version"), version)?;
        }
        if let Some(reader) = changes.reader {
            self.obj.setattr(pyo3::intern!(py, "_reader"), reader)?;
        }
        if let Some(writer) = changes.writer {
            self.obj.setattr(pyo3::intern!(py, "_writer"), writer)?;
        }
        Ok(())
    }

    pub fn slice(&self, start: usize, end: usize) -> Found<Bound<'py, PySlice>> {
        let start = isize::try_from(start).map_err(|_| Stop::NotMine)?;
        let end = isize::try_from(end).map_err(|_| Stop::NotMine)?;
        Ok(PySlice::new(self.obj.py(), start, end, 1))
    }

    pub fn consume(&self, used: usize, line: usize, multi: usize) -> Found<()> {
        let py = self.obj.py();
        if used != 0 {
            self.data
                .del_item(self.slice(0, used)?)
                .map_err(|_| Stop::NotMine)?;
        }
        if self.line != line {
            self.buffer
                .setattr(pyo3::intern!(py, "_next_line_search"), line)?;
        }
        if self.multi != multi {
            self.buffer
                .setattr(pyo3::intern!(py, "_multiple_lines_search"), multi)?;
        }
        Ok(())
    }
}
