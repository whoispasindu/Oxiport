//! The functions that Python calls. They return `NotImplemented` for arguments that the original code has to handle.

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyInt, PyString};

use crate::found::Found;
use crate::host::Host;
use crate::pipeline::{Outcome, Request, run};
use crate::tables::{Encodings, Id, LANGUAGES};

/// The encoding, the confidence, the language and the type of an answer.
type Answer = (
    Option<&'static str>,
    f64,
    Option<&'static str>,
    Option<&'static str>,
);

fn answer(found: &Found) -> Answer {
    (
        found.encoding.map(|id| id.info().name),
        found.confidence,
        found.language.map(|index| LANGUAGES[index as usize]),
        found.mime,
    )
}

/// The arguments that say which encodings may be found.
#[derive(FromPyObject)]
pub struct Choice<'py>(
    Bound<'py, PyAny>,
    Option<Bound<'py, PyAny>>,
    Option<Bound<'py, PyAny>>,
    Bound<'py, PyAny>,
    Bound<'py, PyAny>,
);

fn id(name: &Bound<'_, PyAny>) -> Option<Id> {
    let name = name.cast_exact::<PyString>().ok()?.to_cow().ok()?;
    Id::labelled(&name).filter(|id| id.info().name == name)
}

/// Reads an encoding that may be `None`, which asks for no encoding.
fn optional_id(name: &Bound<'_, PyAny>) -> Option<Option<Id>> {
    if name.is_none() {
        return Some(None);
    }
    id(name).map(Some)
}

fn ids(names: &Bound<'_, PyAny>) -> Option<Encodings> {
    let mut ids = Encodings::default();
    for name in names.try_iter().ok()? {
        ids.add(id(&name.ok()?)?);
    }
    Some(ids)
}

impl Choice<'_> {
    fn read(&self, is_full: bool, is_truncated: bool) -> Option<Request> {
        let era: i64 = self.0.cast::<PyInt>().ok()?.extract().ok()?;
        let mut allowed = Encodings::of_era(era);
        if let Some(names) = &self.1 {
            allowed = allowed.and(ids(names)?);
        }
        if let Some(names) = &self.2 {
            allowed = allowed.without(ids(names)?);
        }
        Some(Request {
            allowed,
            no_match: optional_id(&self.3)?,
            empty: optional_id(&self.4)?,
            is_full,
            is_truncated,
        })
    }
}

/// Returns the best answer, and the name of the argument whose encoding is excluded.
#[pyfunction]
pub fn detect<'py>(
    data: &Bound<'py, PyBytes>,
    choice: Choice<'py>,
    is_truncated: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = data.py();
    let Some(request) = choice.read(false, is_truncated) else {
        return Ok(py.NotImplemented().into_bound(py));
    };
    let host = Host { py, data };
    let Outcome { found, excluded } = run(&host, data.as_bytes(), &request, true)?;
    (found.first().map(answer), excluded).into_bound_py_any(py)
}

/// Returns all answers, and the name of the argument whose encoding is excluded.
#[pyfunction]
pub fn rank<'py>(
    data: &Bound<'py, PyBytes>,
    choice: Choice<'py>,
    is_truncated: bool,
    is_full: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = data.py();
    let Some(request) = choice.read(is_full, is_truncated) else {
        return Ok(py.NotImplemented().into_bound(py));
    };
    let host = Host { py, data };
    let Outcome { found, excluded } = run(&host, data.as_bytes(), &request, false)?;
    let answers: Vec<Answer> = found.iter().map(answer).collect();
    (answers, excluded).into_bound_py_any(py)
}
