//! Measuring text length via `len` or known tokenizer functions.

use std::collections::HashMap;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyInt, PyString};

use crate::stop::{Found, Stop, Watch};

/// Texts up to this UTF-8 byte length are cached during one call.
const MAX_CACHE_BYTES: usize = 16;

/// Known length functions that Rust may execute or call.
#[derive(Debug)]
pub struct Lengths {
    builtin_len: Py<PyAny>,
    function_type: Py<PyAny>,
    tokenizers: Vec<Py<PyAny>>,
}

/// Which length function an instance uses.
pub enum LengthKind<'py> {
    BuiltinLen,
    Tokenizer(Bound<'py, PyAny>),
}

impl Lengths {
    /// Captures `builtins.len`, `types.FunctionType`, and known tokenizer code objects.
    pub fn new(py: Python<'_>, tokenizers: &Bound<'_, PyAny>) -> PyResult<Self> {
        let builtin_len = py.import("builtins")?.getattr("len")?.unbind();
        let function_type = py.import("types")?.getattr("FunctionType")?.unbind();
        let mut codes = Vec::new();
        for item in tokenizers.try_iter()? {
            codes.push(item?.unbind());
        }
        Ok(Self {
            builtin_len,
            function_type,
            tokenizers: codes,
        })
    }

    /// Identifies `_length_function` on `me`, or returns `NotMine` if unsupported.
    pub fn classify<'py>(&self, me: &Bound<'py, PyAny>) -> Found<LengthKind<'py>> {
        let py = me.py();
        let Ok(func) = me.getattr(pyo3::intern!(py, "_length_function")) else {
            return Err(Stop::NotMine);
        };
        if func.is(&self.builtin_len) {
            return Ok(LengthKind::BuiltinLen);
        }
        if func.get_type().is(&self.function_type) {
            let Ok(code) = func.getattr(pyo3::intern!(py, "__code__")) else {
                return Err(Stop::NotMine);
            };
            if self.tokenizers.iter().any(|known| known.is(&code)) {
                return Ok(LengthKind::Tokenizer(func));
            }
        }
        Err(Stop::NotMine)
    }

    /// Visits all held Python objects for garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.builtin_len)?;
        visit.call(&self.function_type)?;
        for code in &self.tokenizers {
            visit.call(code)?;
        }
        Ok(())
    }
}

/// Measures text lengths and polls for signals during loops.
pub trait Measurer {
    /// Returns the length of `text`.
    fn measure(&mut self, text: &str) -> Found<i64>;

    /// Polls for Ctrl+C signals periodically.
    fn step(&mut self) -> Found<()>;
}

/// Pure-Rust character counter for `builtins.len`, safe to use while detached.
#[derive(Default)]
pub struct CharMeasure {
    pub watch: Watch,
}

impl Measurer for CharMeasure {
    fn measure(&mut self, text: &str) -> Found<i64> {
        i64::try_from(text.chars().count()).map_err(|_| Stop::NotMine)
    }

    fn step(&mut self) -> Found<()> {
        self.watch.step()?;
        Ok(())
    }
}

/// Calls a Python tokenizer length function with a short-string cache.
pub struct PyMeasure<'py> {
    func: Bound<'py, PyAny>,
    cache: HashMap<String, i64>,
    pub watch: Watch,
}

impl<'py> PyMeasure<'py> {
    /// Creates a new Python measurer for one call.
    pub fn new(func: Bound<'py, PyAny>) -> Self {
        Self {
            func,
            cache: HashMap::new(),
            watch: Watch::default(),
        }
    }
}

impl Measurer for PyMeasure<'_> {
    fn measure(&mut self, text: &str) -> Found<i64> {
        if text.len() <= MAX_CACHE_BYTES
            && let Some(&cached) = self.cache.get(text)
        {
            return Ok(cached);
        }
        let py = self.func.py();
        let out = self.func.call1((PyString::new(py, text),))?;
        let value = out
            .cast_exact::<PyInt>()
            .map_err(|_| Stop::NotMine)?
            .extract::<i64>()
            .map_err(|_| Stop::NotMine)?;
        if text.len() <= MAX_CACHE_BYTES {
            self.cache.insert(text.to_owned(), value);
        }
        Ok(value)
    }

    fn step(&mut self) -> Found<()> {
        self.watch.step()?;
        Ok(())
    }
}

/// Either pure-Rust character counting or a Python tokenizer measurer.
pub enum AnyMeasure<'py> {
    Chars(CharMeasure),
    Python(PyMeasure<'py>),
}

impl<'py> AnyMeasure<'py> {
    /// Builds a measurer matching `kind`.
    pub fn from_kind(kind: LengthKind<'py>) -> Self {
        match kind {
            LengthKind::BuiltinLen => Self::Chars(CharMeasure::default()),
            LengthKind::Tokenizer(func) => Self::Python(PyMeasure::new(func)),
        }
    }

    /// Mutable reference to the inner signal watch.
    pub fn watch_mut(&mut self) -> &mut Watch {
        match self {
            Self::Chars(inner) => &mut inner.watch,
            Self::Python(inner) => &mut inner.watch,
        }
    }
}

impl Measurer for AnyMeasure<'_> {
    fn measure(&mut self, text: &str) -> Found<i64> {
        match self {
            Self::Chars(inner) => inner.measure(text),
            Self::Python(inner) => inner.measure(text),
        }
    }

    fn step(&mut self) -> Found<()> {
        match self {
            Self::Chars(inner) => inner.step(),
            Self::Python(inner) => inner.step(),
        }
    }
}
