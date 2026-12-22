//! Turns XML into dictionaries.

mod builder;
mod cursor;
mod names;
mod namespaces;
mod options;
mod prolog;
mod scanner;
mod value;

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyNotImplemented, PyString};

use crate::stop::{Outcome, Stop};
use builder::Builder;
use options::Options;
use scanner::{Odd, Scanner};

const EVENTS_BETWEEN_PAUSES: usize = 1 << 14;

/// Does what the original `parse` does, or returns `NotImplemented` before it has any effect.
#[pyfunction]
pub fn parse<'py>(
    xml_input: &Bound<'py, PyAny>,
    encoding: &Bound<'py, PyAny>,
    process_namespaces: &Bound<'py, PyAny>,
    process_comments: &Bound<'py, PyAny>,
    options: &Bound<'py, PyDict>,
    interrupted: &Bound<'py, PyAny>,
    is_file: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = xml_input.py();
    let result = Options::read(process_namespaces, process_comments, options).and_then(|options| {
        if is_file && options.runs_program {
            return Err(Stop::LeaveToPython);
        }
        let (text, is_utf8) = source(xml_input, encoding)?;
        read(py, &text, is_utf8, &options, interrupted)
    });
    match result {
        Ok(Some(item)) => Ok(item),
        Ok(None) => Ok(py.None().into_bound(py)),
        Err(Stop::LeaveToPython) => Ok(PyNotImplemented::get(py).to_owned().into_any()),
        Err(Stop::Raised(error)) => Err(error),
    }
}

/// The document, and whether its own encoding declaration has no say.
fn source<'a>(
    xml_input: &'a Bound<'_, PyAny>,
    encoding: &Bound<'_, PyAny>,
) -> Outcome<(Cow<'a, str>, bool)> {
    let is_text = xml_input.is_exact_instance_of::<PyString>();
    let is_utf8 = if encoding.is_none() {
        is_text
    } else {
        let encoding = encoding
            .cast_exact::<PyString>()
            .map_err(|_| Stop::LeaveToPython)?;
        let name = encoding.to_cow().map_err(|_| Stop::LeaveToPython)?;
        if !name.eq_ignore_ascii_case("utf-8") && !(is_text && name.is_empty()) {
            return Err(Stop::LeaveToPython);
        }
        true
    };
    let text = if let Ok(text) = xml_input.cast_exact::<PyString>() {
        text.to_cow().ok()
    } else if let Ok(bytes) = xml_input.cast_exact::<PyBytes>() {
        std::str::from_utf8(bytes.as_bytes())
            .ok()
            .map(Cow::Borrowed)
    } else {
        None
    };
    Ok((text.ok_or(Stop::LeaveToPython)?, is_utf8))
}

fn read<'py>(
    py: Python<'py>,
    text: &str,
    is_utf8: bool,
    options: &Options<'py>,
    interrupted: &Bound<'py, PyAny>,
) -> Outcome<Option<Bound<'py, PyAny>>> {
    let namespaces = options.process_namespaces.then_some(options.separator);
    let comments = options.process_comments;
    if options.runs_program {
        py.detach(|| {
            let mut scanner = Scanner::new(text, is_utf8, namespaces, comments)?;
            while scanner.next()?.is_some() {}
            Ok::<_, Odd>(())
        })?;
    }
    let mut scanner = Scanner::new(text, is_utf8, namespaces, comments)?;
    let mut builder = Builder::new(py, options, interrupted);
    let mut events = 0;
    while let Some(event) = scanner.next()? {
        builder
            .handle(event, &mut scanner)
            .map_err(|error| match options.runs_program {
                true => Stop::Raised(error),
                false => Stop::LeaveToPython,
            })?;
        events += 1;
        if events % EVENTS_BETWEEN_PAUSES == 0 {
            py.check_signals()?;
            py.detach(|| ());
        }
    }
    Ok(builder.finish())
}
