//! The functions that Python calls. Each returns `NotImplemented` for input that the original code has to handle.

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

use crate::config::Config;
use crate::garbled::{count, looks_garbled};
use crate::pipeline::Session;
use crate::python::read;
use crate::repair::{self, Step};
use crate::stop::{Outcome, Stop};
use crate::{fixes, variants};

type Answer<'py> = PyResult<Bound<'py, PyAny>>;

fn answer<'py>(py: Python<'py>, outcome: Outcome<impl IntoPyObject<'py>>) -> Answer<'py> {
    match outcome {
        Ok(value) => value.into_bound_py_any(py),
        Err(Stop::LeaveToPython) => Ok(py.NotImplemented().into_bound(py)),
        Err(Stop::Raised(error)) => Err(error),
    }
}

/// Gives back the original object if nothing changed.
fn text_or<'py>(original: &Bound<'py, PyAny>, fixed: Option<String>) -> Answer<'py> {
    match fixed {
        Some(fixed) => fixed.into_bound_py_any(original.py()),
        None => Ok(original.clone()),
    }
}

/// The original's `fix_text`.
#[pyfunction]
pub fn fix_text<'py>(text: &Bound<'py, PyAny>, options: &Bound<'py, PyTuple>) -> Answer<'py> {
    let py = text.py();
    let run = || {
        Ok(text_or(
            text,
            Session::new(py).fix_lines(&read(text)?, Config::read(options)?)?,
        )?)
    };
    answer(py, run())
}

/// The original's `fix_and_explain`, as a plain tuple.
#[pyfunction]
pub fn fix_and_explain<'py>(
    text: &Bound<'py, PyAny>,
    options: &Bound<'py, PyTuple>,
) -> Answer<'py> {
    let py = text.py();
    let run = || -> Outcome<(Bound<'py, PyAny>, Option<Vec<Step>>)> {
        let config = Config::read(options)?;
        let mut session = Session::new(py);
        let fixed = session.fix_segment(&read(text)?, config)?;
        Ok((
            text_or(text, fixed)?,
            config.explain.then_some(session.steps),
        ))
    };
    answer(py, run())
}

/// The original's `fix_encoding_and_explain`, as a plain tuple.
#[pyfunction]
pub fn fix_encoding_and_explain<'py>(
    text: &Bound<'py, PyAny>,
    options: &Bound<'py, PyTuple>,
) -> Answer<'py> {
    let py = text.py();
    let run = || -> Outcome<(Bound<'py, PyAny>, Vec<Step>)> {
        let config = Config::read(options)?;
        let mut steps = Vec::new();
        let fixed = if config.fix_encoding {
            repair::fix_encoding(py, &read(text)?, &config, &mut steps)?
        } else {
            None
        };
        Ok((text_or(text, fixed)?, steps))
    };
    answer(py, run())
}

/// The original's `fixes.unescape_html`.
#[pyfunction]
pub fn unescape_html<'py>(text: &Bound<'py, PyAny>) -> Answer<'py> {
    let py = text.py();
    answer(
        py,
        read(text).and_then(|text| fixes::unescape_html(py, &text)),
    )
}

/// The original's `fixes.decode_inconsistent_utf8`.
#[pyfunction]
pub fn decode_inconsistent_utf8<'py>(text: &Bound<'py, PyAny>) -> Answer<'py> {
    let py = text.py();
    answer(
        py,
        read(text).and_then(|text| repair::decode_inconsistent_utf8(py, &text)),
    )
}

/// The original's `badness.badness`.
#[pyfunction]
pub fn badness<'py>(text: &Bound<'py, PyAny>) -> Answer<'py> {
    let py = text.py();
    answer(
        py,
        read(text).and_then(|text| Ok(count(py, &text, usize::MAX)?)),
    )
}

/// The original's `badness.is_bad`.
#[pyfunction]
pub fn is_bad<'py>(text: &Bound<'py, PyAny>) -> Answer<'py> {
    let py = text.py();
    answer(
        py,
        read(text).and_then(|text| Ok(looks_garbled(py, &text)?)),
    )
}

/// Decodes `utf-8-variants` without errors.
#[pyfunction]
pub fn decode_variants<'py>(bytes: &Bound<'py, PyBytes>) -> Answer<'py> {
    answer(
        bytes.py(),
        variants::decode(bytes.as_bytes()).ok_or(Stop::LeaveToPython),
    )
}
