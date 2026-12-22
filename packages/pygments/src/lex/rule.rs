//! The pattern of a rule.

use std::sync::{Arc, OnceLock};

use pyo3::exceptions::PyNotImplementedError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyString, PyTuple};

use crate::position::Positions;
use crate::regex::{FirstBytes, Memory, NoAnswer, Pattern, Program};

/// A pattern that works like `re.compile(pattern, flags).match`, but is only compiled when it is needed.
#[pyclass(frozen, module = "oxiport_pygments._core")]
pub struct Rule {
    #[pyo3(get)]
    pattern: Py<PyAny>,
    #[pyo3(get)]
    flags: i32,
    parsed: Option<Pattern>,
    program: OnceLock<Option<Arc<Program>>>,
    compiled: PyOnceLock<Py<PyAny>>,
}

impl Rule {
    /// The pattern for the matcher in Rust, or None if only `re` supports it.
    pub fn program(&self) -> Option<Arc<Program>> {
        let prepare = || Program::new(self.parsed.as_ref()?).map(Arc::new);
        self.program.get_or_init(prepare).clone()
    }

    /// The bytes that a match can start with.
    pub fn first_bytes(&self) -> FirstBytes {
        let parsed = self.parsed.as_ref();
        parsed.map_or(FirstBytes::ANY, Pattern::first_bytes)
    }

    /// The number of groups, or None if it is not known.
    pub fn groups(&self) -> Option<usize> {
        self.parsed.as_ref().map(|pattern| pattern.groups)
    }

    /// The `match` method of the compiled pattern.
    pub fn compiled<'py>(&self, py: Python<'py>) -> PyResult<&Bound<'py, PyAny>> {
        let compile = || {
            let pattern = (&self.pattern, self.flags);
            let compiled = py.import("re")?.call_method1("compile", pattern)?;
            PyResult::Ok(compiled.getattr("match")?.unbind())
        };
        let compiled = self.compiled.get_or_try_init(py, compile)?;
        Ok(compiled.bind(py))
    }
}

#[pymethods]
impl Rule {
    /// Raises the usual error if the pattern is not valid.
    #[new]
    fn new(pattern: &Bound<'_, PyAny>, flags: i32) -> PyResult<Self> {
        let source = pattern.extract::<String>().ok();
        let parsed = source.map(|source| Pattern::parse(pattern.py(), &source, flags));
        let rule = Self {
            pattern: pattern.clone().unbind(),
            flags,
            parsed: parsed.transpose()?.flatten(),
            program: OnceLock::new(),
            compiled: PyOnceLock::new(),
        };
        if rule.parsed.is_none() {
            rule.compiled(pattern.py())?;
        }
        Ok(rule)
    }

    #[pyo3(signature = (*arguments, **options))]
    fn __call__<'py>(
        &self,
        arguments: &Bound<'py, PyTuple>,
        options: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.compiled(arguments.py())?.call(arguments, options)
    }

    /// Everything else that the `match` method of a pattern has, such as `__self__`.
    fn __getattr__<'py>(&self, name: &Bound<'py, PyString>) -> PyResult<Bound<'py, PyAny>> {
        self.compiled(name.py())?.getattr(name)
    }

    /// Whether Rust can run the pattern.
    #[getter]
    fn parsed(&self) -> bool {
        self.parsed.is_some()
    }

    /// The spans of a match and its groups as found by Rust, or None if there is no match.
    fn spans(&self, text: &str, at: usize) -> PyResult<Option<Vec<(isize, isize)>>> {
        let unsupported = || PyNotImplementedError::new_err("only `re` can run this pattern");
        let program = self.program().ok_or_else(unsupported)?;
        let positions = Positions::new(text);
        let mut memory = Memory::default();
        let start = positions.byte(text, at);
        match program.matches(text, start, &mut memory) {
            Ok(false) => return Ok(None),
            Ok(true) => {}
            Err(NoAnswer::Interrupted(error)) => return Err(error),
            Err(NoAnswer::AskPython) => return Err(unsupported()),
        }
        let character = |at| positions.character(text, at).try_into().unwrap_or(-1);
        let span = |group| {
            memory
                .group(group)
                .map_or((-1, -1), |(start, end)| (character(start), character(end)))
        };
        Ok(Some((0..=program.groups).map(span).collect()))
    }

    fn __deepcopy__<'py>(this: Bound<'py, Self>, _memo: &Bound<'py, PyAny>) -> Bound<'py, Self> {
        this
    }

    fn __reduce__<'py>(this: &Bound<'py, Self>) -> (Bound<'py, PyAny>, (Py<PyAny>, i32)) {
        let rule = this.get();
        let pattern = rule.pattern.clone_ref(this.py());
        (this.get_type().into_any(), (pattern, rule.flags))
    }
}
