//! What Python can call.

use std::sync::Arc;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::guard::Guard;
use crate::normal::normal;
use crate::path::Bounds;
use crate::scan::{Scan, Wanted};
use crate::spec::Spec;
use crate::table::Table;
use crate::translate::{Kind, Line, translate};

/// The classes and functions of the library, and all patterns that are in use.
#[pyclass(frozen, module = "oxiport_pathspec._core")]
#[derive(Debug)]
pub struct Library {
    guard: Guard,
    table: Table,
    /// `NORMALIZE_PATH_SEPS`, and what it had when the library was loaded.
    separators: Py<PyList>,
    usual: Arc<Separators>,
    /// The classes of paths that have no side effects.
    paths: Vec<Py<PyAny>>,
    fspath: Py<PyAny>,
}

/// Separators that Rust can replace.
type Separators = Vec<(Py<PyAny>, String)>;

fn read_separators<'py>(values: impl Iterator<Item = Bound<'py, PyAny>>) -> Option<Separators> {
    values
        .map(|value| {
            let text = value.cast_exact::<PyString>().ok()?.to_cow().ok()?;
            let text = (!text.is_empty()).then(|| text.into_owned())?;
            Some((value.unbind(), text))
        })
        .collect()
}

impl Library {
    /// The patterns of a spec if Rust can use them.
    pub fn current(&self, spec: &Bound<'_, PyAny>) -> PyResult<Option<Arc<Spec>>> {
        let py = spec.py();
        if !self.guard.is_unchanged(py)? {
            return Ok(None);
        }
        let Ok(backend) = spec.getattr(intern!(py, "_backend")) else {
            return Ok(None);
        };
        match self.table.get(&backend) {
            Some(None) => return Ok(None),
            Some(Some(known)) if known.is_current(&backend, &self.guard)? => {
                return Ok(Some(known));
            }
            _ => (),
        }
        let new = Spec::new(&backend, &self.guard)?.map(Arc::new);
        if crate::guard::class_of(&backend, &self.guard.backends).is_some() {
            self.table.set(&backend, new.clone())?;
        }
        match new {
            Some(new) if new.is_current(&backend, &self.guard)? => Ok(Some(new)),
            _ => Ok(None),
        }
    }

    /// The separators to replace. `None` stands for the usual ones, if the program did not change them.
    fn separators(&self, wanted: &Bound<'_, PyAny>) -> Option<Arc<Separators>> {
        if wanted.is_none() {
            let now = self.separators.bind(wanted.py());
            let is_usual = now.len() == self.usual.len()
                && now
                    .iter()
                    .zip(self.usual.iter())
                    .all(|(now, usual)| now.is(&usual.0));
            return is_usual.then(|| Arc::clone(&self.usual));
        }
        if let Ok(list) = wanted.cast_exact::<PyList>() {
            return read_separators(list.iter()).map(Arc::new);
        }
        read_separators(wanted.cast_exact::<PyTuple>().ok()?.iter()).map(Arc::new)
    }

    /// The text of a file name. Only ordinary ones.
    fn text<'py>(&self, file: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyString>>> {
        if let Ok(text) = file.cast_exact::<PyString>() {
            return Ok(Some(text.clone()));
        }
        let own = file.get_type_ptr().cast();
        if !self.paths.iter().any(|class| class.as_ptr() == own) {
            return Ok(None);
        }
        let text = self.fspath.bind(file.py()).call1((file,))?;
        Ok(text.cast_into_exact().ok())
    }

    /// Compares a file with the patterns. Gives nothing if the original code has to do it.
    pub fn answer<'py>(
        &self,
        spec: &Spec,
        file: &Bound<'py, PyAny>,
        wanted: &Bound<'py, PyAny>,
        bounds: &mut Bounds,
    ) -> PyResult<Option<(Bound<'py, PyAny>, Bound<'py, PyAny>)>> {
        let py = file.py();
        let Some(separators) = self.separators(wanted) else {
            return Ok(None);
        };
        let Some(text) = self.text(file)? else {
            return Ok(None);
        };
        let Ok(text) = text.to_cow() else {
            return Ok(None);
        };
        let text = normal(&text, &separators);
        if text.contains('\n') {
            return Ok(None);
        }
        let none = || py.None().into_bound(py);
        Ok(Some(match spec.find(py, &bounds.split(&text))? {
            Some((include, index)) => (include.bind(py).clone(), index.bind(py).clone()),
            None => (none(), none()),
        }))
    }
}

#[pymethods]
impl Library {
    /// `modules` are the names in `pathspec`, `util`, `pattern`, `simple.pathspec`, `simple.gitignore`,
    /// `gitignore.base` and `gitignore.spec`.
    #[new]
    fn new(
        modules: [Bound<'_, PyDict>; 7],
        backends: Vec<Bound<'_, PyAny>>,
        patterns: Vec<Bound<'_, PyAny>>,
        paths: Vec<Py<PyAny>>,
        is_same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let [_, util, ..] = &modules;
        let util = util.as_any();
        let separators = util
            .get_item("NORMALIZE_PATH_SEPS")?
            .cast_into::<PyList>()?;
        Ok(Self {
            guard: Guard::new(&modules, &backends, &patterns, is_same)?,
            table: Table::default(),
            usual: Arc::new(read_separators(separators.iter()).unwrap_or_default()),
            separators: separators.unbind(),
            paths,
            fspath: util.get_item("os")?.getattr("fspath")?.unbind(),
        })
    }

    /// The regular expression of a line, and whether it includes files. `class` is the class of the pattern.
    fn regex(
        &self,
        class: &Bound<'_, PyAny>,
        line: &Bound<'_, PyAny>,
        is_spec: bool,
    ) -> PyResult<Option<(Option<String>, Option<bool>)>> {
        let py = line.py();
        if !self.guard.can_read(class)? {
            return Ok(None);
        }
        let Some(line) = line.cast_exact::<PyString>().ok() else {
            return Ok(None);
        };
        let Ok(line) = line.to_cow() else {
            return Ok(None);
        };
        let kind = if is_spec { Kind::Spec } else { Kind::Basic };
        py.check_signals()?;
        Ok(translate(&line, kind).map(|line| match line {
            Line::Nothing => (None, None),
            Line::Regex(regex, is_included) => (Some(regex), Some(is_included)),
        }))
    }

    /// Whether a file fits the patterns of a spec.
    fn is_match<'py>(
        &self,
        spec: &Bound<'py, PyAny>,
        file: &Bound<'py, PyAny>,
        separators: &Bound<'py, PyAny>,
        slow: &Bound<'py, PyAny>,
    ) -> PyResult<bool> {
        self.check(spec, file, separators, slow)?.0.is_truthy()
    }

    /// What a file is, and the number of the pattern that says so.
    fn check<'py>(
        &self,
        spec: &Bound<'py, PyAny>,
        file: &Bound<'py, PyAny>,
        separators: &Bound<'py, PyAny>,
        slow: &Bound<'py, PyAny>,
    ) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
        if let Some(current) = self.current(spec)? {
            let mut bounds = Bounds::default();
            if let Some(answer) = self.answer(&current, file, separators, &mut bounds)? {
                return Ok(answer);
            }
        }
        slow.call1((spec, file, separators))?.extract()
    }

    /// The files that fit the patterns of a spec.
    fn matches(
        own: Py<Self>,
        spec: Py<PyAny>,
        files: &Bound<'_, PyAny>,
        separators: Py<PyAny>,
        negate: Py<PyAny>,
        slow: Py<PyAny>,
    ) -> PyResult<Scan> {
        Scan::new(own, spec, files, separators, Wanted::Files(negate), slow)
    }

    /// All files, with what they are and the number of the pattern that says so.
    fn answers(
        own: Py<Self>,
        spec: Py<PyAny>,
        files: &Bound<'_, PyAny>,
        separators: Py<PyAny>,
        slow: Py<PyAny>,
    ) -> PyResult<Scan> {
        Scan::new(own, spec, files, separators, Wanted::Answers, slow)
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.guard.traverse(&visit)?;
        visit.call(&self.separators)?;
        visit.call(&self.fspath)
    }
}
