//! Why the Rust code gave up on an input, and what happens then.

use std::sync::atomic::{AtomicBool, Ordering};

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyType;

/// The error types of `NumberParseException`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    InvalidCountryCode = 0,
    NotANumber = 1,
    TooShortAfterIdd = 2,
    TooShortNsn = 3,
    TooLong = 4,
}

/// The reason for stopping early.
#[derive(Debug)]
pub enum Stop {
    /// The original Python code has to handle this input.
    Decline,
    /// The text is not a phone number: raise `NumberParseException`.
    Refuse(Refusal, &'static str),
    /// Python code raised an exception.
    Raise(PyErr),
}

/// The result of a step that can stop early.
pub type Step<T> = Result<T, Stop>;

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Raise(error)
    }
}

/// The message of an error that the original raises while it handles another one.
pub const NOTHING_AFTER_PLUS: &str = "Could not interpret numbers after plus-sign.";

impl Refusal {
    /// The exception is made when Python raises it, so that it knows the one that a program was handling.
    fn error(self, py: Python<'_>, message: &'static str) -> PyResult<PyErr> {
        static CLASS: PyOnceLock<Py<PyType>> = PyOnceLock::new();
        let class = CLASS.import(
            py,
            "oxiport_phonenumbers.phonenumberutil",
            "NumberParseException",
        )?;
        Ok(PyErr::from_type(class.clone(), (self as i32, message)))
    }
}

static USE_ORIGINAL: AtomicBool = AtomicBool::new(false);

/// Leave everything to the original Python code, because a program replaced a part of the library.
#[pyfunction]
pub fn use_original(always: bool) {
    USE_ORIGINAL.store(always, Ordering::Relaxed);
}

/// Give up at once if a program replaced a part of the library.
pub fn check_original() -> Step<()> {
    if USE_ORIGINAL.load(Ordering::Relaxed) {
        return Err(Stop::Decline);
    }
    Ok(())
}

/// Give a result to Python. It is `NotImplemented` if the original Python code has to handle the input.
pub fn answer<'py, T: IntoPyObjectExt<'py>>(
    py: Python<'py>,
    work: impl FnOnce() -> Step<T>,
) -> PyResult<Bound<'py, PyAny>> {
    match check_original().and_then(|()| work()) {
        Ok(value) => value.into_bound_py_any(py),
        Err(Stop::Raise(error)) => Err(error),
        Err(Stop::Refuse(kind, message)) if message != NOTHING_AFTER_PLUS => {
            Err(kind.error(py, message)?)
        }
        Err(_) => Ok(py.NotImplemented().into_bound(py)),
    }
}
