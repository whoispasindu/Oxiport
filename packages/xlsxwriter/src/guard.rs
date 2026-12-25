//! Notices when a program has changed something that the Rust code repeats.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

/// Names in a module or class, and what they stood for when the library was loaded.
type Saved = Vec<(Py<PyString>, Py<PyAny>)>;

/// What one part of the Rust code repeats.
#[derive(Debug)]
pub struct Watch {
    /// Methods of the object that is worked on. A subclass may have others.
    methods: Saved,
    names: Vec<(Py<PyDict>, Saved)>,
    others: Vec<(Py<PyAny>, Saved)>,
}

fn save(names: &[&str], owner: &Bound<'_, PyAny>, is_module: bool) -> PyResult<Saved> {
    let save = |name: &&str| {
        let name = PyString::intern(owner.py(), name);
        let value = if is_module {
            owner.get_item(&name)?
        } else {
            owner.getattr(&name)?
        };
        Ok((name.unbind(), value.unbind()))
    };
    names.iter().map(save).collect()
}

fn are_attributes_same(owner: &Bound<'_, PyAny>, saved: &Saved) -> bool {
    saved
        .iter()
        .all(|(name, value)| owner.getattr(name).is_ok_and(|now| now.is(value)))
}

impl Watch {
    pub fn new(class: &Bound<'_, PyAny>, methods: &[&str]) -> PyResult<Self> {
        Ok(Self {
            methods: save(methods, class, false)?,
            names: Vec::new(),
            others: Vec::new(),
        })
    }

    /// Also watches names of a module.
    pub fn module(mut self, module: &Bound<'_, PyDict>, names: &[&str]) -> PyResult<Self> {
        let saved = save(names, module.as_any(), true)?;
        self.names.push((module.clone().unbind(), saved));
        Ok(self)
    }

    /// Also watches attributes of a class that is not the one of the object.
    pub fn class(mut self, class: &Bound<'_, PyAny>, names: &[&str]) -> PyResult<Self> {
        let saved = save(names, class, false)?;
        self.others.push((class.clone().unbind(), saved));
        Ok(self)
    }

    /// Whether everything is as it was for an object with this class and these attributes.
    pub fn is_unchanged(&self, class: &Bound<'_, PyAny>, own: &Bound<'_, PyDict>) -> bool {
        let py = class.py();
        let is_name_same = |module: &Py<PyDict>, saved: &Saved| {
            let module = module.bind(py);
            saved.iter().all(|(name, value)| {
                let now = module.get_item(name).ok().flatten();
                now.is_some_and(|now| now.is(value))
            })
        };
        are_attributes_same(class, &self.methods)
            && self
                .methods
                .iter()
                .all(|(name, _)| !own.contains(name).unwrap_or(true))
            && self
                .names
                .iter()
                .all(|(module, saved)| is_name_same(module, saved))
            && self
                .others
                .iter()
                .all(|(class, saved)| are_attributes_same(class.bind(py), saved))
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for (module, saved) in &self.names {
            visit.call(module)?;
            saved.iter().try_for_each(|(_, value)| visit.call(value))?;
        }
        for (class, saved) in &self.others {
            visit.call(class)?;
            saved.iter().try_for_each(|(_, value)| visit.call(value))?;
        }
        self.methods
            .iter()
            .try_for_each(|(_, value)| visit.call(value))
    }
}
