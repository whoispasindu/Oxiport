//! Dispatch guarded operations and translate a decline into Python None.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::checks::{Road, dependencies};
use crate::guard::Guard;
use crate::headers::Fields;
use crate::names::{Modules, Names};
use crate::objects::boolean;
use crate::stop::{Found, Stop, finish};
use crate::{events, receive, send};

#[derive(Debug)]
struct Inner {
    names: Names,
    normalize: Guard,
    request: Guard,
    response: Guard,
    receive: Guard,
    receive_head: Guard,
    send: Guard,
    send_head: Guard,
}

/// Python references are released together when the module is collected.
#[derive(Debug)]
#[pyclass(module = "oxiport_h11._core")]
pub struct Library(Option<Box<Inner>>);

impl Library {
    fn run<T>(&self, work: impl FnOnce(&Inner) -> Found<T>) -> PyResult<Option<T>> {
        finish(self.0.as_deref().ok_or(Stop::NotMine).and_then(work))
    }
}

#[pymethods]
impl Library {
    #[new]
    fn new<'py>(same: &Bound<'py, PyAny>, modules: &Bound<'py, PyTuple>) -> PyResult<Self> {
        let m = Modules::load(modules)?;
        let names = Names::load(same.py(), &m)?;
        let guard = |road| dependencies(same, &m, &names, road);
        Ok(Self(Some(Box::new(Inner {
            normalize: guard(Road::Normalize)?,
            request: guard(Road::Request)?,
            response: guard(Road::Response)?,
            receive: guard(Road::Receive)?,
            receive_head: guard(Road::ReceiveHead)?,
            send: guard(Road::Send)?,
            send_head: guard(Road::SendHead)?,
            names,
        }))))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(inner) = &self.0 {
            inner.names.traverse(&visit)?;
            inner.normalize.traverse(&visit)?;
            inner.request.traverse(&visit)?;
            inner.response.traverse(&visit)?;
            inner.receive.traverse(&visit)?;
            inner.receive_head.traverse(&visit)?;
            inner.send.traverse(&visit)?;
            inner.send_head.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    fn normalize<'py>(
        &self,
        headers: &Bound<'py, PyAny>,
        parsed: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.run(|inner| {
            let py = headers.py();
            inner.normalize.check(py)?;
            Fields::normalize(headers, boolean(parsed)?)?.object(py, &inner.names)
        })
    }

    fn request(
        &self,
        event: &Bound<'_, PyAny>,
        method: &Bound<'_, PyAny>,
        headers: &Bound<'_, PyAny>,
        target: &Bound<'_, PyAny>,
        version: &Bound<'_, PyAny>,
        parsed: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        self.run(|inner| {
            inner.request.check(event.py())?;
            events::request(
                &inner.names,
                event,
                method,
                headers,
                target,
                version,
                parsed,
            )
        })
    }

    fn response(
        &self,
        event: &Bound<'_, PyAny>,
        headers: &Bound<'_, PyAny>,
        status: &Bound<'_, PyAny>,
        version: &Bound<'_, PyAny>,
        reason: &Bound<'_, PyAny>,
        parsed: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        self.run(|inner| {
            inner.response.check(event.py())?;
            events::response(
                &inner.names,
                event,
                headers,
                status,
                version,
                reason,
                parsed,
            )
        })
    }

    fn next_event<'py>(
        &self,
        connection: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.run(|inner| {
            inner.receive.check(connection.py())?;
            receive::next(&inner.names, connection, &inner.receive_head)
        })
    }

    fn send<'py>(
        &self,
        connection: &Bound<'py, PyAny>,
        event: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.run(|inner| {
            inner.send.check(connection.py())?;
            send::encode(&inner.names, connection, event, &inner.send_head)
        })
    }
}
