//! The patterns of a backend, ready for Rust.

use std::borrow::Cow;
use std::sync::{Mutex, PoisonError};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyString, PyTuple, PyType};

use crate::guard::{Guard, class_of};
use crate::path::Path;
use crate::program::{Fit, Program};
use crate::regex;

/// The flags of a regular expression without special flags.
const UNICODE: u32 = 32;

/// One pattern.
#[derive(Debug)]
struct Rule {
    item: Py<PyAny>,
    pattern: Py<PyAny>,
    class: Py<PyType>,
    index: Py<PyAny>,
    include: Py<PyAny>,
    regex: Py<PyAny>,
    /// `None` is for expressions that only Python can use.
    program: Option<Program>,
}

/// The patterns of a backend.
#[derive(Debug)]
pub struct Spec {
    rules: Vec<Rule>,
    list: Py<PyList>,
    backend: usize,
    /// The classes of the patterns, one bit each.
    classes: u32,
    /// What `pattern.last_change` was. Every change of a pattern replaces it.
    change: Mutex<Py<PyAny>>,
}

/// What a file is, and the number of the pattern that says so.
pub type Answer<'s> = Option<(&'s Py<PyAny>, &'s Py<PyAny>)>;

/// The list of patterns in a backend, if it has only its usual attributes.
fn list_of<'py>(backend: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyList>>> {
    let py = backend.py();
    let own = backend
        .getattr(intern!(py, "__dict__"))?
        .cast_into::<PyDict>()?;
    if own.len() != 2 {
        return Ok(None);
    }
    let is_reversed = own.get_item(intern!(py, "_is_reversed"))?;
    if !is_reversed.is_some_and(|value| value.is(PyBool::new(py, true))) {
        return Ok(None);
    }
    let list = own.get_item(intern!(py, "_patterns"))?;
    Ok(list.and_then(|list| list.cast_into_exact().ok()))
}

/// Whether a pattern has attributes of its own, which can hide its methods.
fn has_own_names(pattern: &Bound<'_, PyAny>) -> bool {
    let names = pattern.getattr(intern!(pattern.py(), "__dict__"));
    names.is_ok_and(|names| names.len().is_ok_and(|count| count > 0))
}

impl Rule {
    fn new(item: Bound<'_, PyAny>, guard: &Guard) -> PyResult<Option<(Self, usize)>> {
        let py = item.py();
        let Ok((index, pattern)) = item
            .cast_exact::<PyTuple>()
            .map_err(PyErr::from)
            .and_then(|pair| pair.extract::<(Bound<'_, PyAny>, Bound<'_, PyAny>)>())
        else {
            return Ok(None);
        };
        let Some(class) = class_of(&pattern, &guard.patterns) else {
            return Ok(None);
        };
        let (Ok(include), Ok(regex)) = (
            pattern.getattr(intern!(py, "include")),
            pattern.getattr(intern!(py, "regex")),
        ) else {
            return Ok(None);
        };
        let is_regex = regex.get_type_ptr().cast() == guard.regex.as_ptr();
        if !include.is_instance_of::<PyBool>() || !is_regex || has_own_names(&pattern) {
            return Ok(None);
        }
        let rule = Self {
            program: program(&regex)?,
            index: index.unbind(),
            include: include.unbind(),
            regex: regex.unbind(),
            class: pattern.get_type().unbind(),
            pattern: pattern.unbind(),
            item: item.unbind(),
        };
        Ok(Some((rule, class)))
    }

    fn is_current(&self, py: Python<'_>) -> bool {
        let pattern = self.pattern.bind(py);
        let is_same =
            |name, value: &Py<PyAny>| pattern.getattr(name).is_ok_and(|now| now.is(value));
        pattern.get_type().is(&self.class)
            && !has_own_names(pattern)
            && is_same(intern!(py, "include"), &self.include)
            && is_same(intern!(py, "regex"), &self.regex)
    }

    fn find(&self, py: Python<'_>, path: &Path<'_>) -> PyResult<Option<Fit>> {
        if let Some(program) = &self.program {
            return Ok(program.find(path));
        }
        let search = intern!(py, "search");
        let found = self.regex.bind(py).call_method1(search, (path.text,))?;
        if found.is_none() {
            return Ok(None);
        }
        let groups = found.call_method0(intern!(py, "groupdict"))?;
        let mark = groups.call_method1(intern!(py, "get"), (intern!(py, "ps_d"),))?;
        Ok(Some(if mark.is_truthy()? {
            Fit::Directory
        } else {
            Fit::Plain
        }))
    }
}

/// Reads the regular expression of a pattern.
fn program(regex: &Bound<'_, PyAny>) -> PyResult<Option<Program>> {
    let py = regex.py();
    let is_plain = regex.getattr(intern!(py, "flags"))?.extract::<u32>()? == UNICODE;
    let text = regex.getattr(intern!(py, "pattern"))?;
    let Some(text) = text.cast_exact::<PyString>().ok().filter(|_| is_plain) else {
        return Ok(None);
    };
    let text = text.to_cow().unwrap_or(Cow::Borrowed(""));
    Ok(regex::read(&text))
}

impl Spec {
    /// Reads the patterns. Gives nothing for unusual ones.
    pub fn new(backend: &Bound<'_, PyAny>, guard: &Guard) -> PyResult<Option<Self>> {
        let Some(number) = class_of(backend, &guard.backends) else {
            return Ok(None);
        };
        let Some(list) = list_of(backend)? else {
            return Ok(None);
        };
        let change = guard.last_change(backend.py())?;
        let mut rules = Vec::with_capacity(list.len());
        let mut classes = 0;
        for item in &list {
            let Some((rule, class)) = Rule::new(item, guard)? else {
                return Ok(None);
            };
            rules.push(rule);
            classes |= 1 << class;
        }
        Ok(Some(Self {
            rules,
            list: list.unbind(),
            backend: number,
            classes,
            change: Mutex::new(change.unbind()),
        }))
    }

    /// Whether the backend and its patterns are still the same.
    pub fn is_current(&self, backend: &Bound<'_, PyAny>, guard: &Guard) -> PyResult<bool> {
        let py = backend.py();
        if !guard.is_backend(backend, self.backend) {
            return Ok(false);
        }
        let Some(list) = list_of(backend)?.filter(|list| list.is(&self.list)) else {
            return Ok(false);
        };
        Ok(list.len() == self.rules.len()
            && list
                .iter()
                .zip(&self.rules)
                .all(|(item, rule)| item.is(&rule.item))
            && self.are_rules_current(guard.last_change(py)?)
            && guard.are_classes_unchanged(py, self.backend, self.classes))
    }

    /// Looks at the patterns only if there was a change of any pattern.
    fn are_rules_current(&self, change: Bound<'_, PyAny>) -> bool {
        let known = || self.change.lock().unwrap_or_else(PoisonError::into_inner);
        if change.is(&*known()) {
            return true;
        }
        for rule in &self.rules {
            if !rule.is_current(change.py()) {
                return false;
            }
        }
        let old = std::mem::replace(&mut *known(), change.unbind());
        drop(old);
        true
    }

    /// Does what `match_file` of the backend does. The patterns are in reverse order.
    pub fn find(&self, py: Python<'_>, path: &Path<'_>) -> PyResult<Answer<'_>> {
        let is_git = self.backend == 1;
        let mut answer = None;
        for rule in &self.rules {
            let Some(fit) = rule.find(py, path)? else {
                continue;
            };
            if !is_git || fit == Fit::Plain {
                return Ok(Some((&rule.include, &rule.index)));
            }
            answer = answer.or(Some((&rule.include, &rule.index)));
        }
        Ok(answer)
    }
}
