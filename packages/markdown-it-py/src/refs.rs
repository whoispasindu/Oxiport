//! The link references of `env`. New ones are only written when the whole parse worked.

use std::collections::HashMap;
use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::config::{Outcome, Stop};

pub struct Reference {
    pub label: String,
    pub title: Arc<str>,
    pub href: Arc<str>,
    pub map: (usize, usize),
}

/// The address and title of a reference.
type Target = (Arc<str>, Arc<str>);

pub struct Refs {
    env: Py<PyDict>,
    before: Option<Py<PyDict>>,
    /// What was already looked up in `before`.
    seen: HashMap<String, Option<Target>>,
    added: Vec<Reference>,
    places: HashMap<String, usize>,
    duplicates: Vec<Reference>,
}

fn exact_string(value: Option<Bound<'_, PyAny>>) -> Outcome<Arc<str>> {
    let value = value.ok_or(Stop::Decline)?;
    let value = value.cast_exact::<PyString>().map_err(|_| Stop::Decline)?;
    Ok(Arc::from(&*value.to_cow().map_err(|_| Stop::Decline)?))
}

impl Refs {
    /// Reads what is in `env`, and declines if it is not what the library puts there.
    pub fn new(env: &Bound<'_, PyDict>) -> Outcome<Self> {
        let before = match env.get_item("references")? {
            None => None,
            Some(found) => Some(
                found
                    .cast_exact::<PyDict>()
                    .map_err(|_| Stop::Decline)?
                    .clone()
                    .unbind(),
            ),
        };
        if let Some(found) = env.get_item("duplicate_refs")? {
            found.cast_exact::<PyList>().map_err(|_| Stop::Decline)?;
        }
        Ok(Refs {
            env: env.clone().unbind(),
            before,
            seen: HashMap::new(),
            added: Vec::new(),
            places: HashMap::new(),
            duplicates: Vec::new(),
        })
    }

    /// Whether `"references" in env`.
    pub fn exist(&self) -> bool {
        self.before.is_some() || !self.added.is_empty()
    }

    /// The address and title of a label.
    pub fn find(&mut self, label: &str) -> Outcome<Option<Target>> {
        if let Some(found) = self.places.get(label).and_then(|at| self.added.get(*at)) {
            return Ok(Some((found.href.clone(), found.title.clone())));
        }
        if let Some(found) = self.seen.get(label) {
            return Ok(found.clone());
        }
        let found = self.look_up(label)?;
        self.seen.insert(label.to_owned(), found.clone());
        Ok(found)
    }

    fn look_up(&self, label: &str) -> Outcome<Option<Target>> {
        let Some(before) = &self.before else {
            return Ok(None);
        };
        Python::attach(|py| {
            let Some(found) = before.bind(py).get_item(label)? else {
                return Ok(None);
            };
            if found.is_none() {
                return Ok(None);
            }
            let found = found.cast_exact::<PyDict>().map_err(|_| Stop::Decline)?;
            if found.is_empty() {
                return Ok(None);
            }
            let href = exact_string(found.get_item("href")?)?;
            Ok(Some((href, exact_string(found.get_item("title")?)?)))
        })
    }

    pub fn add(&mut self, reference: Reference) -> Outcome<()> {
        let known = self.places.contains_key(&reference.label)
            || match &self.before {
                Some(before) => {
                    Python::attach(|py| before.bind(py).contains(reference.label.as_str()))?
                }
                None => false,
            };
        if known {
            self.duplicates.push(reference);
        } else {
            self.places
                .insert(reference.label.clone(), self.added.len());
            self.added.push(reference);
        }
        Ok(())
    }

    /// Puts the new references into `env`.
    pub fn commit(&self, py: Python<'_>) -> PyResult<()> {
        let env = self.env.bind(py);
        if !self.added.is_empty() {
            let table = match &self.before {
                Some(before) => before.bind(py).clone(),
                None => {
                    let table = PyDict::new(py);
                    env.set_item("references", &table)?;
                    table
                }
            };
            for reference in &self.added {
                let entry = PyDict::new(py);
                entry.set_item("title", &*reference.title)?;
                entry.set_item("href", &*reference.href)?;
                entry.set_item("map", vec![reference.map.0, reference.map.1])?;
                table.set_item(&reference.label, entry)?;
            }
        }
        for reference in &self.duplicates {
            let entry = PyDict::new(py);
            entry.set_item("title", &*reference.title)?;
            entry.set_item("href", &*reference.href)?;
            entry.set_item("label", &reference.label)?;
            entry.set_item("map", vec![reference.map.0, reference.map.1])?;
            let list = match env.get_item("duplicate_refs")? {
                Some(list) => list,
                None => {
                    let list = PyList::empty(py).into_any();
                    env.set_item("duplicate_refs", &list)?;
                    list
                }
            };
            list.call_method1("append", (entry,))?;
        }
        Ok(())
    }
}
