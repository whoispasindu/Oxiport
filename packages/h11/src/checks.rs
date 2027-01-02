//! The Python names behind each native step.

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::guard::Guard;
use crate::names::{Modules, Names};
use crate::objects::require;
use crate::state::{Event, Machine, Role};
use crate::stop::{Found, Stop};

/// A native step. The two head steps come on top of `Receive` and `Send`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Road {
    Normalize,
    Request,
    Response,
    Receive,
    ReceiveHead,
    Send,
    SendHead,
}

type Targets<'py> = Vec<(Bound<'py, PyAny>, &'static [&'static str])>;

pub fn dependencies<'py>(
    same: &Bound<'py, PyAny>,
    m: &Modules<'py>,
    n: &Names,
    road: Road,
) -> PyResult<Guard> {
    let mut targets = Targets::new();
    match road {
        Road::Normalize => normalize(&mut targets, m, n),
        Road::Request => request(&mut targets, m, n),
        Road::Response => response(&mut targets, m, n),
        Road::Receive => {
            machine(&mut targets, m, n);
            readers(&mut targets, m, n);
        }
        Road::Send => {
            machine(&mut targets, m, n);
            writers(&mut targets, m, n);
        }
        Road::ReceiveHead => {
            head(&mut targets, m, n);
            head_readers(&mut targets, m);
        }
        Road::SendHead => {
            head(&mut targets, m, n);
            head_writers(&mut targets, m, n);
        }
    }
    Guard::new(same, &targets)
}

fn normalize<'py>(targets: &mut Targets<'py>, m: &Modules<'py>, n: &Names) {
    let py = m.events.py();
    targets.extend([
        (
            m.headers.clone(),
            &[
                "Headers",
                "normalize_and_validate",
                "bytesify",
                "validate",
                "_field_name_re",
                "_field_value_re",
                "_content_length_re",
                "CONTENT_LENGTH_MAX_DIGITS",
            ] as &[&str],
        ),
        (m.util.clone(), &["bytesify", "validate"] as &[&str]),
        (
            n.headers.bind(py).clone(),
            &["__init__", "__len__", "__getitem__", "_full_items"] as &[&str],
        ),
    ]);
}

fn request<'py>(targets: &mut Targets<'py>, m: &Modules<'py>, n: &Names) {
    normalize(targets, m, n);
    let py = m.events.py();
    targets.extend([
        (
            m.events.clone(),
            &[
                "Headers",
                "normalize_and_validate",
                "bytesify",
                "Request",
                "method_re",
                "request_target_re",
                "validate",
            ] as &[&str],
        ),
        (
            n.request.bind(py).clone(),
            &["__init__", "method", "target", "headers", "http_version"] as &[&str],
        ),
    ]);
}

fn response<'py>(targets: &mut Targets<'py>, m: &Modules<'py>, n: &Names) {
    normalize(targets, m, n);
    let py = m.events.py();
    targets.extend([
        (
            m.events.clone(),
            &[
                "Headers",
                "normalize_and_validate",
                "bytesify",
                "Response",
                "InformationalResponse",
                "_ResponseBase",
            ] as &[&str],
        ),
        (
            n.response_base.bind(py).clone(),
            &[
                "__init__",
                "status_code",
                "reason",
                "headers",
                "http_version",
            ] as &[&str],
        ),
        (n.response.bind(py).clone(), &["__post_init__"] as &[&str]),
        (
            n.informational_response.bind(py).clone(),
            &["__post_init__"] as &[&str],
        ),
    ]);
}

fn machine<'py>(targets: &mut Targets<'py>, m: &Modules<'py>, n: &Names) {
    let py = m.events.py();
    targets.extend([
        (
            m.connection.clone(),
            &[
                "READERS",
                "WRITERS",
                "Request",
                "Response",
                "InformationalResponse",
                "Data",
                "EndOfMessage",
                "ConnectionClosed",
                "CLIENT",
                "SERVER",
                "SEND_BODY",
                "ERROR",
            ] as &[&str],
        ),
        (
            n.connection.bind(py).clone(),
            &[
                "_process_event",
                "_respond_to_state_changes",
                "_get_io_object",
                "_server_switch_event",
                "our_state",
                "their_state",
            ] as &[&str],
        ),
        (
            m.state.clone(),
            &[
                "EVENT_TRIGGERED_TRANSITIONS",
                "STATE_TRIGGERED_TRANSITIONS",
                "CLIENT",
                "SERVER",
                "DONE",
                "MUST_CLOSE",
                "MIGHT_SWITCH_PROTOCOL",
                "Request",
                "Response",
            ] as &[&str],
        ),
        (
            n.connection_state.bind(py).clone(),
            &[
                "process_event",
                "_fire_event_triggered_transitions",
                "_fire_state_triggered_transitions",
            ] as &[&str],
        ),
        (
            n.data.bind(py).clone(),
            &["__init__", "data", "chunk_start", "chunk_end"] as &[&str],
        ),
        (
            n.end_of_message.bind(py).clone(),
            &["__init__", "headers"] as &[&str],
        ),
        (
            n.headers.bind(py).clone(),
            &["__init__", "__bool__", "_full_items"] as &[&str],
        ),
    ]);
}

fn readers<'py>(targets: &mut Targets<'py>, m: &Modules<'py>, n: &Names) {
    let py = m.events.py();
    targets.extend([
        (
            m.connection.clone(),
            &[
                "NEED_DATA",
                "PAUSED",
                "DONE",
                "MIGHT_SWITCH_PROTOCOL",
                "SWITCHED_PROTOCOL",
            ] as &[&str],
        ),
        (
            n.connection.bind(py).clone(),
            &["_extract_next_receive_event"] as &[&str],
        ),
        (
            m.events.clone(),
            &["Headers", "normalize_and_validate"] as &[&str],
        ),
        (m.buffer.clone(), &["blank_line_regex"] as &[&str]),
        (
            n.receive_buffer.bind(py).clone(),
            &[
                "__len__",
                "__bool__",
                "_extract",
                "maybe_extract_at_most",
                "maybe_extract_lines",
                "maybe_extract_next_line",
            ] as &[&str],
        ),
        (
            m.readers.clone(),
            &[
                "Data",
                "EndOfMessage",
                "validate",
                "_decode_header_lines",
                "chunk_header_re",
            ] as &[&str],
        ),
        (
            n.content_length_reader.bind(py).clone(),
            &["__init__", "__call__"] as &[&str],
        ),
        (
            n.chunked_reader.bind(py).clone(),
            &["__init__", "__call__"] as &[&str],
        ),
        (n.http10_reader.bind(py).clone(), &["__call__"] as &[&str]),
    ]);
}

fn writers<'py>(targets: &mut Targets<'py>, m: &Modules<'py>, n: &Names) {
    let py = m.events.py();
    targets.extend([
        (
            n.connection.bind(py).clone(),
            &["send_with_data_passthrough"] as &[&str],
        ),
        (
            m.writers.clone(),
            &["Data", "EndOfMessage", "write_headers"] as &[&str],
        ),
        (n.body_writer.bind(py).clone(), &["__call__"] as &[&str]),
        (
            n.content_length_writer.bind(py).clone(),
            &["__init__", "send_data", "send_eom"] as &[&str],
        ),
        (
            n.chunked_writer.bind(py).clone(),
            &["send_data", "send_eom"] as &[&str],
        ),
        (
            n.http10_writer.bind(py).clone(),
            &["send_data", "send_eom"] as &[&str],
        ),
    ]);
}

fn head<'py>(targets: &mut Targets<'py>, m: &Modules<'py>, n: &Names) {
    request(targets, m, n);
    response(targets, m, n);
    let py = m.events.py();
    targets.extend([
        (
            m.connection.clone(),
            &[
                "_body_framing",
                "_keep_alive",
                "get_comma_header",
                "has_expect_100_continue",
            ] as &[&str],
        ),
        (
            m.headers.clone(),
            &["get_comma_header", "has_expect_100_continue"] as &[&str],
        ),
        (
            n.connection_state.bind(py).clone(),
            &[
                "process_keep_alive_disabled",
                "process_client_switch_proposal",
            ] as &[&str],
        ),
    ]);
}

fn head_readers<'py>(targets: &mut Targets<'py>, m: &Modules<'py>) {
    targets.extend([(
        m.readers.clone(),
        &[
            "Request",
            "Response",
            "InformationalResponse",
            "_obsolete_line_fold",
            "obs_fold_re",
            "header_field_re",
            "request_line_re",
            "status_line_re",
        ] as &[&str],
    )]);
}

fn head_writers<'py>(targets: &mut Targets<'py>, m: &Modules<'py>, n: &Names) {
    let py = m.events.py();
    targets.extend([
        (m.connection.clone(), &["set_comma_header"] as &[&str]),
        (
            n.connection.bind(py).clone(),
            &["_clean_up_response_headers_for_sending"] as &[&str],
        ),
        (m.headers.clone(), &["set_comma_header"] as &[&str]),
        (n.headers.bind(py).clone(), &["raw_items"] as &[&str]),
        (
            m.writers.clone(),
            &["write_request", "write_any_response"] as &[&str],
        ),
    ]);
}

fn row<'py>(py: Python<'py>, n: &Names, before: Machine, role: Role) -> Found<Bound<'py, PyDict>> {
    let table = n
        .event_rows
        .bind(py)
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    let states = table.get_item(n.role(role))?.ok_or(Stop::NotMine)?;
    let states = states.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
    let events = states
        .get_item(n.sentinel(before.state(role)))?
        .ok_or(Stop::NotMine)?;
    events
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)
}

/// Also catch edits made inside the original transition dictionaries.
pub fn transition(
    py: Python<'_>,
    n: &Names,
    before: Machine,
    after: Machine,
    role: Role,
    event: Event,
) -> Found<()> {
    let (key, target) = match event {
        Event::Request => {
            let server = row(py, n, before, Role::Server)?;
            let change = server
                .get_item((&n.request, &n.client))?
                .ok_or(Stop::NotMine)?;
            require(change.is(&n.send_response))?;
            (&n.request, &n.send_body)
        }
        Event::Information(_) => (&n.informational_response, &n.send_response),
        Event::Response(_) => (&n.response, &n.send_body),
        Event::Data => (&n.data, &n.send_body),
        Event::End => (&n.end_of_message, &n.done),
        Event::Close => return Err(Stop::NotMine),
    };
    let active = row(py, n, before, role)?
        .get_item(key)?
        .ok_or(Stop::NotMine)?;
    require(active.is(target))?;
    let pairs = n
        .state_rows
        .bind(py)
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    let pair = (n.sentinel(after.client), n.sentinel(after.server));
    require(pairs.get_item(pair)?.is_none())
}
