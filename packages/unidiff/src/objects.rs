//! The Python objects populated by the parser.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyList, PyString};

use crate::hunks::{Kind, Numbers};
use crate::stop::{Found, Stop};

/// Keeps the original classes and shared strings.
#[derive(Debug)]
pub struct Classes {
    pub patch: Py<PyAny>,
    pub file: Py<PyAny>,
    pub info: Py<PyAny>,
    pub hunk: Py<PyAny>,
    pub line: Py<PyAny>,
    pub kinds: [Py<PyAny>; 5],
    pub dev_null: Py<PyAny>,
    allocate: Py<PyAny>,
}

impl Classes {
    pub fn new(module: &Bound<'_, PyAny>) -> PyResult<Self> {
        let get = |name| module.get_item(name).map(Bound::unbind);
        Ok(Self {
            patch: get("PatchSet")?,
            file: get("PatchedFile")?,
            info: get("PatchInfo")?,
            hunk: get("Hunk")?,
            line: get("Line")?,
            kinds: [
                get("LINE_TYPE_ADDED")?,
                get("LINE_TYPE_REMOVED")?,
                get("LINE_TYPE_CONTEXT")?,
                get("LINE_TYPE_NO_NEWLINE")?,
                get("LINE_TYPE_EMPTY")?,
            ],
            dev_null: get("DEV_NULL")?,
            allocate: module
                .py()
                .import("builtins")?
                .getattr("object")?
                .getattr("__new__")?
                .unbind(),
        })
    }

    pub fn line<'py>(
        &self,
        py: Python<'py>,
        kind: Kind,
        value: Bound<'py, PyString>,
        numbers: Numbers<'py>,
        no: Option<usize>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let [added, removed, context, marker, empty] = &self.kinds;
        let kind = match kind {
            Kind::Added => added,
            Kind::Removed => removed,
            Kind::Context => context,
            Kind::Marker => marker,
            Kind::Empty => empty,
        };
        let line = self.allocate.bind(py).call1((&self.line,))?;
        line.setattr(pyo3::intern!(py, "source_line_no"), numbers.source)?;
        line.setattr(pyo3::intern!(py, "target_line_no"), numbers.target)?;
        line.setattr(pyo3::intern!(py, "diff_line_no"), no)?;
        line.setattr(pyo3::intern!(py, "line_type"), kind)?;
        line.setattr(pyo3::intern!(py, "value"), value)?;
        Ok(line)
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.allocate)?;
        let classes = [
            &self.patch,
            &self.file,
            &self.info,
            &self.hunk,
            &self.line,
            &self.dev_null,
        ];
        for value in classes.into_iter().chain(&self.kinds) {
            visit.call(value)?;
        }
        Ok(())
    }
}

/// Confirms an exact library class before using its underlying list.
pub fn exact_list<'py>(me: &Bound<'py, PyAny>, class: &Py<PyAny>) -> Found<Bound<'py, PyList>> {
    if !me.get_type().is(class) {
        return Err(Stop::NotMine);
    }
    Ok(list(me)?.clone())
}

pub fn list<'a, 'py>(me: &'a Bound<'py, PyAny>) -> PyResult<&'a Bound<'py, PyList>> {
    Ok(me.cast::<PyList>()?)
}

pub fn append<'py>(me: &Bound<'py, PyAny>, value: Bound<'py, PyAny>) -> PyResult<()> {
    list(me)?.append(value)
}
