//! Compares many files with the same patterns.

use std::sync::Arc;
use std::time::{Duration, Instant};

use pyo3::exceptions::{PyRuntimeError, PyStopIteration};
use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyFrozenSet, PyIterator, PyList, PySet, PyTuple};

use crate::library::Library;
use crate::path::Bounds;
use crate::spec::Spec;

/// After how many files the clock is read.
const OFTEN: u32 = 64;
/// After what time other threads and Ctrl+C get a chance.
const PAUSE: Duration = Duration::from_millis(5);

/// What the caller wants to have.
#[derive(Debug)]
pub enum Wanted {
    /// The files that fit, or with a true value the ones that do not fit.
    Files(Py<PyAny>),
    /// All files, with what they are and the number of the pattern.
    Answers,
}

/// Gives the results for files, one after the other.
#[pyclass(module = "oxiport_pathspec._core")]
#[derive(Debug)]
pub struct Scan {
    library: Py<Library>,
    spec: Py<PyAny>,
    files: Py<PyIterator>,
    separators: Py<PyAny>,
    wanted: Wanted,
    slow: Py<PyAny>,
    /// Whether the next file comes without running code of the program.
    is_quiet: bool,
    bounds: Bounds,
}

/// Whether going through the files runs no code of the program.
fn is_quiet(files: &Bound<'_, PyAny>) -> bool {
    files.is_exact_instance_of::<PyList>()
        || files.is_exact_instance_of::<PyTuple>()
        || files.is_exact_instance_of::<PySet>()
        || files.is_exact_instance_of::<PyFrozenSet>()
}

/// A generator can not raise `StopIteration` itself.
fn no_stop(py: Python<'_>, error: PyErr) -> PyErr {
    if !error.is_instance_of::<PyStopIteration>(py) {
        return error;
    }
    let other = PyRuntimeError::new_err("generator raised StopIteration");
    other.set_cause(py, Some(error));
    other
}

impl Scan {
    pub fn new(
        library: Py<Library>,
        spec: Py<PyAny>,
        files: &Bound<'_, PyAny>,
        separators: Py<PyAny>,
        wanted: Wanted,
        slow: Py<PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            library,
            spec,
            files: files.try_iter()?.unbind(),
            separators,
            wanted,
            slow,
            is_quiet: is_quiet(files),
            bounds: Bounds::default(),
        })
    }

    /// What a file is. The patterns that are kept in `current` are thrown away if code of the program ran.
    fn answer<'py>(
        &mut self,
        file: &Bound<'py, PyAny>,
        current: &mut Option<Arc<Spec>>,
    ) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
        let py = file.py();
        let library = self.library.bind(py).get();
        if current.is_none() {
            *current = library.current(self.spec.bind(py))?;
        }
        if let Some(spec) = &current {
            let separators = self.separators.bind(py);
            let found = library.answer(spec, file, separators, &mut self.bounds)?;
            if let Some(answer) = found {
                return Ok(answer);
            }
        }
        *current = None;
        let answer = self.slow.bind(py);
        answer
            .call1((&self.spec, file, &self.separators))?
            .extract()
    }
}

#[pymethods]
impl Scan {
    fn __iter__(own: PyRef<'_, Self>) -> PyRef<'_, Self> {
        own
    }

    fn __next__<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let mut current = None;
        let mut count = 0;
        let mut start = None;
        loop {
            count += 1;
            if count % OFTEN == 0 && start.get_or_insert_with(Instant::now).elapsed() > PAUSE {
                py.check_signals()?;
                py.detach(std::thread::yield_now);
                current = None;
                start = None;
            }
            let Some(file) = self.files.bind(py).clone().next() else {
                return Ok(None);
            };
            let file = file?;
            if !self.is_quiet {
                current = None;
            }
            let (include, index) = self
                .answer(&file, &mut current)
                .map_err(|error| no_stop(py, error))?;
            let Wanted::Files(negate) = &self.wanted else {
                return Ok(Some((file, include, index).into_pyobject(py)?.into_any()));
            };
            let is_true =
                |value: &Bound<'_, PyAny>| value.is_truthy().map_err(|error| no_stop(py, error));
            if is_true(negate.bind(py))? != is_true(&include)? {
                return Ok(Some(file));
            }
        }
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Wanted::Files(negate) = &self.wanted {
            visit.call(negate)?;
        }
        visit.call(&self.library)?;
        visit.call(&self.spec)?;
        visit.call(&self.files)?;
        visit.call(&self.separators)?;
        visit.call(&self.slow)
    }
}
