//! Why the Rust code gave up on an input, and what happens then.

use pyo3::call::PyCallArgs;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyDict;
use pyo3::{IntoPyObjectExt, intern};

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

impl Refusal {
    fn error(self, py: Python<'_>, message: &str) -> PyResult<PyErr> {
        static CLASS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let class = CLASS.import(
            py,
            "oxiport_phonenumbers.phonenumberutil",
            "NumberParseException",
        )?;
        Ok(PyErr::from_value(class.call1((self as i32, message))?))
    }
}

static PYTHON_CODE: PyOnceLock<Py<PyDict>> = PyOnceLock::new();

/// Remember the Python function that handles what the Rust function of the same name declines.
#[pyfunction]
pub fn set_fallback(py: Python<'_>, name: &str, function: Bound<'_, PyAny>) -> PyResult<()> {
    let functions = PYTHON_CODE.get_or_init(py, || PyDict::new(py).unbind());
    functions.bind(py).set_item(name, function)
}

/// Turn the result of a Rust function into its Python result, calling the original's code after a decline.
pub fn finish<'py, T, A>(
    py: Python<'py>,
    result: Step<T>,
    name: &str,
    args: A,
) -> PyResult<Bound<'py, PyAny>>
where
    T: IntoPyObjectExt<'py>,
    A: PyCallArgs<'py>,
{
    match result {
        Ok(value) => value.into_bound_py_any(py),
        Err(Stop::Raise(error)) => Err(error),
        Err(Stop::Refuse(kind, message)) => Err(kind.error(py, message)?),
        Err(Stop::Decline) => {
            let functions = PYTHON_CODE.get_or_init(py, || PyDict::new(py).unbind());
            functions
                .bind(py)
                .as_any()
                .call_method1(intern!(py, "__getitem__"), (name,))?
                .call1(args)
        }
    }
}
