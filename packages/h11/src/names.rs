//! Python objects shared by the native paths.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::state::{Role, State};
use crate::stop::{Found, Stop};

#[derive(Debug)]
pub struct Modules<'py> {
    pub connection: Bound<'py, PyAny>,
    pub events: Bound<'py, PyAny>,
    pub headers: Bound<'py, PyAny>,
    pub readers: Bound<'py, PyAny>,
    pub buffer: Bound<'py, PyAny>,
    pub state: Bound<'py, PyAny>,
    pub util: Bound<'py, PyAny>,
    pub writers: Bound<'py, PyAny>,
}

impl<'py> Modules<'py> {
    pub fn load(modules: &Bound<'py, PyTuple>) -> PyResult<Self> {
        Ok(Self {
            connection: modules.get_item(0)?,
            events: modules.get_item(1)?,
            headers: modules.get_item(2)?,
            readers: modules.get_item(3)?,
            buffer: modules.get_item(4)?,
            state: modules.get_item(5)?,
            util: modules.get_item(6)?,
            writers: modules.get_item(7)?,
        })
    }
}

macro_rules! names {
    ($($field:ident: $module:ident.$name:literal),* $(,)?) => {
        #[derive(Debug)]
        pub struct Names {
            pub new_object: Py<PyAny>,
            pub set: Py<PyAny>,
            $(pub $field: Py<PyAny>,)*
        }

        impl Names {
            pub fn load(py: Python<'_>, modules: &Modules<'_>) -> PyResult<Self> {
                let object = py.get_type::<PyAny>();
                Ok(Self {
                    new_object: object.getattr(pyo3::intern!(py, "__new__"))?.unbind(),
                    set: object.getattr(pyo3::intern!(py, "__setattr__"))?.unbind(),
                    $($field: modules.$module.getattr(pyo3::intern!(py, $name))?.unbind(),)*
                })
            }

            pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
                visit.call(&self.new_object)?;
                visit.call(&self.set)?;
                $(visit.call(&self.$field)?;)*
                Ok(())
            }
        }
    };
}

names! {
    connection: connection."Connection",
    readers: connection."READERS",
    writers: connection."WRITERS",
    need_data: connection."NEED_DATA",
    paused: connection."PAUSED",
    request: events."Request",
    response: events."Response",
    informational_response: events."InformationalResponse",
    data: events."Data",
    end_of_message: events."EndOfMessage",
    connection_closed: events."ConnectionClosed",
    response_base: events."_ResponseBase",
    headers: headers."Headers",
    content_length_reader: readers."ContentLengthReader",
    chunked_reader: readers."ChunkedReader",
    http10_reader: readers."Http10Reader",
    read_request: readers."maybe_read_from_IDLE_client",
    read_response: readers."maybe_read_from_SEND_RESPONSE_server",
    expect_nothing: readers."expect_nothing",
    receive_buffer: buffer."ReceiveBuffer",
    connection_state: state."ConnectionState",
    event_rows: state."EVENT_TRIGGERED_TRANSITIONS",
    state_rows: state."STATE_TRIGGERED_TRANSITIONS",
    switch_connect: state."_SWITCH_CONNECT",
    switch_upgrade: state."_SWITCH_UPGRADE",
    client: state."CLIENT",
    server: state."SERVER",
    idle: state."IDLE",
    send_response: state."SEND_RESPONSE",
    send_body: state."SEND_BODY",
    done: state."DONE",
    must_close: state."MUST_CLOSE",
    closed: state."CLOSED",
    error: state."ERROR",
    might_switch_protocol: state."MIGHT_SWITCH_PROTOCOL",
    switched_protocol: state."SWITCHED_PROTOCOL",
    content_length_writer: writers."ContentLengthWriter",
    chunked_writer: writers."ChunkedWriter",
    http10_writer: writers."Http10Writer",
    body_writer: writers."BodyWriter",
    write_request: writers."write_request",
    write_response: writers."write_any_response",
}

impl Names {
    pub fn role(&self, role: Role) -> &Py<PyAny> {
        match role {
            Role::Client => &self.client,
            Role::Server => &self.server,
        }
    }

    pub fn sentinel(&self, state: State) -> &Py<PyAny> {
        match state {
            State::Idle => &self.idle,
            State::SendResponse => &self.send_response,
            State::Body => &self.send_body,
            State::Done => &self.done,
            State::MustClose => &self.must_close,
            State::Closed => &self.closed,
            State::Error => &self.error,
            State::MightSwitch => &self.might_switch_protocol,
            State::Switched => &self.switched_protocol,
        }
    }

    pub fn state(&self, value: &Bound<'_, PyAny>) -> Found<State> {
        [
            State::Idle,
            State::SendResponse,
            State::Body,
            State::Done,
            State::MustClose,
            State::Closed,
            State::Error,
            State::MightSwitch,
            State::Switched,
        ]
        .into_iter()
        .find(|&state| value.is(self.sentinel(state)))
        .ok_or(Stop::NotMine)
    }
}
