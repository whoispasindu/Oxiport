//! What Python calls.

use std::sync::atomic::{AtomicBool, Ordering};

use pyo3::exceptions::{PyRecursionError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyInt, PyList, PyString, PyTuple};

use crate::chars::learn;
use crate::convert::{Maker, list_notes};
use crate::cursor::{Note, Options, Parser};
use crate::stop::{Outcome, Stop, answer};
use crate::strict::{self, Fault};
use crate::value::Value;
use crate::write::{Style, dump};

const LONG: usize = 1 << 10;
const SHORT: usize = 200;
const SHALLOW: usize = 40;
const SPARE: usize = 40;
const WIDEST: i64 = 1000;

/// A dictionary, a key in it, and the value that it should have.
type Watched = (Py<PyAny>, Py<PyString>, Py<PyAny>);

/// Repairs JSON. Each method returns `NotImplemented` if the original Python code has to do the work.
#[pyclass(frozen, module = "oxiport_json_repair._core")]
pub struct Repairer {
    is_paused: AtomicBool,
    watched: Vec<Watched>,
    collections: Vec<(Py<PyAny>, Py<PyAny>)>,
    loads: Py<PyAny>,
    dumps: Py<PyAny>,
}

struct Request {
    wants_object: bool,
    skips_check: bool,
    is_logging: bool,
    options: Options,
}

struct Repaired {
    value: Value,
    is_valid: bool,
    notes: Vec<Note>,
    deepest: usize,
}

#[pymethods]
impl Repairer {
    /// Takes the attributes that a program may replace, the collections that it may change with a copy of each,
    /// `json.loads` and `json.dumps`.
    #[new]
    fn new(
        watched: Vec<Watched>,
        collections: Vec<(Py<PyAny>, Py<PyAny>)>,
        loads: Py<PyAny>,
        dumps: Py<PyAny>,
    ) -> Self {
        Self {
            is_paused: AtomicBool::new(false),
            watched,
            collections,
            loads,
            dumps,
        }
    }

    /// Leaves everything to Python from now on, or stops doing so.
    fn pause(&self, is_paused: bool) {
        self.is_paused.store(is_paused, Ordering::Relaxed);
    }

    /// Whether the library is as it was when it was loaded.
    fn is_ready(&self, py: Python<'_>) -> bool {
        !self.is_paused.load(Ordering::Relaxed)
            && self.watched.iter().all(|(names, name, value)| {
                names
                    .bind(py)
                    .get_item(name)
                    .is_ok_and(|found| found.is(value))
            })
            && self
                .collections
                .iter()
                .all(|(used, copy)| used.bind(py).eq(copy).unwrap_or(false))
    }

    /// Repairs a text. The flags are `return_objects`, `skip_json_loads`, `logging`, `stream_stable`, `strict` and
    /// whether the rest of the text may be read as valid JSON.
    fn repair<'py>(
        &self,
        text: &Bound<'py, PyAny>,
        flags: &Bound<'py, PyTuple>,
        dumps_args: &Bound<'py, PyDict>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = text.py();
        if !self.is_ready(py) {
            return Ok(py.NotImplemented().into_bound(py));
        }
        let result = answer(self.run(text, flags, dumps_args))?;
        Ok(result.unwrap_or_else(|| py.NotImplemented().into_bound(py)))
    }
}

impl Repairer {
    fn load<'py>(&self, text: &Bound<'py, PyString>) -> Outcome<Option<Bound<'py, PyAny>>> {
        let py = text.py();
        match self.loads.bind(py).call1((text,)) {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.is_instance_of::<PyValueError>(py) => Ok(None),
            Err(error) if error.is_instance_of::<PyRecursionError>(py) => Err(Stop::LeaveToPython),
            Err(error) => Err(Stop::Raised(error)),
        }
    }

    fn run<'py>(
        &self,
        text: &Bound<'py, PyAny>,
        flags: &Bound<'py, PyTuple>,
        dumps_args: &Bound<'py, PyDict>,
    ) -> Outcome<Bound<'py, PyAny>> {
        let py = text.py();
        let mut request = Request::read(flags)?;
        let original = text
            .cast_exact::<PyString>()
            .map_err(|_| Stop::LeaveToPython)?;
        if !request.skips_check && original.len()? > SHORT {
            if let Some(value) = self.load(original)? {
                return if request.is_logging {
                    Ok((value, PyList::empty(py)).into_pyobject(py)?.into_any())
                } else if request.wants_object {
                    Ok(value)
                } else {
                    self.write(&value, dumps_args)
                };
            }
            request.skips_check = true;
        }
        let text: Vec<char> = original
            .to_cow()
            .map_err(|_| Stop::LeaveToPython)?
            .chars()
            .collect();
        learn(py, &text)?;
        let repaired = if text.len() > LONG {
            py.detach(|| repair_text(text, &request))?
        } else {
            repair_text(text, &request)?
        };
        if repaired.deepest > SHALLOW && is_too_deep(py, repaired.deepest)? {
            return Err(Stop::LeaveToPython);
        }
        self.answer(py, &repaired, &request, dumps_args)
    }

    fn answer<'py>(
        &self,
        py: Python<'py>,
        repaired: &Repaired,
        request: &Request,
        dumps_args: &Bound<'py, PyDict>,
    ) -> Outcome<Bound<'py, PyAny>> {
        if request.is_logging {
            let value = Maker::new(py).make(&repaired.value)?;
            let notes = list_notes(py, &repaired.notes)?;
            return Ok((value, notes).into_pyobject(py)?.into_any());
        }
        if request.wants_object {
            return Ok(Maker::new(py).make(&repaired.value)?);
        }
        if repaired.value.is_nothing() && !repaired.is_valid {
            return Ok(PyString::new(py, "").into_any());
        }
        if let Some(style) = read_style(dumps_args)? {
            return Ok(dump(&repaired.value, &style).to_python(py)?.into_any());
        }
        let value = Maker::new(py).make(&repaired.value)?;
        self.write(&value, dumps_args)
    }

    fn write<'py>(
        &self,
        value: &Bound<'py, PyAny>,
        dumps_args: &Bound<'py, PyDict>,
    ) -> Outcome<Bound<'py, PyAny>> {
        let dumps = self.dumps.bind(value.py());
        Ok(dumps.call((value,), Some(dumps_args))?)
    }
}

impl Request {
    fn read(flags: &Bound<'_, PyTuple>) -> Outcome<Self> {
        let flags = flags
            .iter()
            .map(|flag| flag.cast::<PyBool>().ok().map(|flag| flag.is_true()))
            .collect::<Option<Vec<bool>>>();
        match flags.as_deref() {
            Some(
                &[
                    wants_object,
                    skips_check,
                    is_logging,
                    stable,
                    strict,
                    suffix,
                ],
            ) => Ok(Self {
                wants_object,
                skips_check,
                is_logging,
                options: Options {
                    strict,
                    stable,
                    suffix,
                },
            }),
            _ => Err(Stop::LeaveToPython),
        }
    }
}

fn repair_text(text: Vec<char>, request: &Request) -> Outcome<Repaired> {
    if !request.skips_check {
        match strict::read_all(&text) {
            Ok(value) => {
                return Ok(Repaired {
                    value,
                    is_valid: true,
                    notes: Vec::new(),
                    deepest: 0,
                });
            }
            Err(Fault::Invalid) => {}
            Err(Fault::LeaveToPython) => return Err(Stop::LeaveToPython),
        }
    }
    let mut parser = Parser::new(text, request.options, request.is_logging);
    let value = parser.read();
    if let Some(error) = parser.error.take() {
        return Err(Stop::Raised(error));
    }
    if parser.is_given_up.get() {
        return Err(Stop::LeaveToPython);
    }
    Ok(Repaired {
        value: value?,
        is_valid: false,
        deepest: parser.deepest(),
        notes: parser.notes.unwrap_or_default(),
    })
}

/// Whether the original would make more calls inside each other than Python allows.
fn is_too_deep(py: Python<'_>, calls: usize) -> PyResult<bool> {
    let sys = py.import("sys")?;
    let limit: usize = sys.call_method0("getrecursionlimit")?.extract()?;
    let Some(room) = limit.checked_sub(calls + SPARE) else {
        return Ok(true);
    };
    Ok(sys.call_method1("_getframe", (room,)).is_ok())
}

fn read_style(options: &Bound<'_, PyDict>) -> PyResult<Option<Style>> {
    let mut style = Style {
        ascii: true,
        indent: None,
    };
    for (name, value) in options.iter() {
        let name = name.cast_into::<PyString>()?;
        if name.eq("ensure_ascii")
            && let Ok(value) = value.cast::<PyBool>()
        {
            style.ascii = value.is_true();
        } else if name.eq("indent") && value.is_none() {
            style.indent = None;
        } else if name.eq("indent")
            && let Ok(width) = value.cast_exact::<PyInt>()
            && let Ok(width @ ..=WIDEST) = width.extract::<i64>()
        {
            style.indent = Some(" ".repeat(usize::try_from(width).unwrap_or(0)));
        } else {
            return Ok(None);
        }
    }
    Ok(Some(style))
}
