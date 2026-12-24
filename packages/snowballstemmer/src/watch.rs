//! Notices whether a program changed a class, one of its tables or a module.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};
use pyo3::{PyTraverseError, PyVisit};

/// What `copyreg` and reading annotations add to a class without changing what it does.
const ADDED_BY_PYTHON: [&str; 4] = [
    "__slotnames__",
    "__annotations__",
    "__annotate_func__",
    "__annotations_cache__",
];

/// The contents of the dictionary of a class or module at the time of the import.
pub struct Snapshot {
    names: Py<PyDict>,
    copy: Py<PyDict>,
    is_module: bool,
}

impl Snapshot {
    pub fn of_class(names: Bound<'_, PyDict>) -> PyResult<Self> {
        Ok(Self {
            copy: names.copy()?.unbind(),
            names: names.unbind(),
            is_module: false,
        })
    }

    pub fn of_module(names: Bound<'_, PyDict>) -> PyResult<Self> {
        Ok(Self {
            is_module: true,
            ..Self::of_class(names)?
        })
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.names)?;
        visit.call(&self.copy)
    }

    pub fn contains(&self, name: &Bound<'_, PyAny>) -> PyResult<bool> {
        self.names.bind(name.py()).contains(name)
    }

    pub fn get<'py>(&self, name: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.names.bind(name.py()).get_item(name)
    }

    /// Whether every name that matters still has the same value.
    pub fn is_unchanged(&self, py: Python<'_>) -> PyResult<bool> {
        let (names, copy) = (self.names.bind(py), self.copy.bind(py));
        if names.eq(copy)? {
            return Ok(true);
        }
        for (name, original) in copy.iter() {
            let is_same = names
                .get_item(&name)?
                .is_some_and(|value| value.is(&original));
            if !is_same && !self.is_unimportant(&name)? {
                return Ok(false);
            }
        }
        for (name, value) in names.iter() {
            if !copy.contains(&name)? && !self.is_unimportant(&name)? {
                return Ok(false);
            }
            copy.set_item(name, value)?;
        }
        Ok(true)
    }

    /// Whether Python itself sets this name, such as `__spec__` when a module is loaded again.
    fn is_unimportant(&self, name: &Bound<'_, PyAny>) -> PyResult<bool> {
        let Ok(name) = name.cast_exact::<PyString>() else {
            return Ok(false);
        };
        let name = name.extract::<String>()?;
        Ok(if self.is_module {
            name.starts_with("__")
        } else {
            ADDED_BY_PYTHON.contains(&name.as_str())
        })
    }
}

/// The lists and sets of a class, which a program can change without replacing them.
pub struct Tables {
    current: Py<PyList>,
    copies: Py<PyList>,
}

impl Tables {
    pub fn new(current: Py<PyList>, copies: Py<PyList>) -> Self {
        Self { current, copies }
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.current)?;
        visit.call(&self.copies)
    }

    pub fn is_unchanged(&self, py: Python<'_>) -> PyResult<bool> {
        self.current.bind(py).eq(self.copies.bind(py))
    }
}
