//! All states of a lexer class.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use pyo3::{PyTraverseError, PyVisit};

use super::action::Types;
use super::state::{Ready, State};

/// The processed rules of a lexer class.
#[pyclass(frozen, module = "oxiport_pygments._core")]
#[derive(Default)]
pub struct Table {
    numbers: HashMap<String, usize>,
    names: Vec<String>,
    states: Vec<State>,
    /// Whether no rule needs a function in Python.
    pub is_pure: bool,
}

/// Read the processed rules of a lexer class. Return None if only Python can run them.
#[pyfunction]
pub fn prepare(rules_of: &Bound<'_, PyDict>) -> PyResult<Option<Table>> {
    let mut table = Table::default();
    for name in rules_of.keys() {
        let Ok(name) = name.extract::<String>() else {
            return Ok(None);
        };
        table.numbers.insert(name.clone(), table.names.len());
        table.names.push(name);
    }
    let types = Types::load(rules_of.py())?;
    for rules in rules_of.values() {
        let Ok(rules) = rules.cast_into_exact::<PyList>() else {
            return Ok(None);
        };
        let Some(state) = State::read(&rules, &table, &types)? else {
            return Ok(None);
        };
        table.states.push(state);
    }
    table.is_pure = table.states.iter().all(State::is_pure);
    Ok(Some(table))
}

#[pymethods]
impl Table {
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.traverse(&visit)
    }
}

impl Table {
    pub fn rules(&self) -> impl Iterator<Item = &Ready> {
        self.states.iter().flat_map(|state| &state.rules)
    }

    pub fn number(&self, name: &str) -> Option<usize> {
        self.numbers.get(name).copied()
    }

    pub fn name(&self, number: usize) -> &str {
        self.names.get(number).map_or("", String::as_str)
    }

    /// The numbers of some states, or None if one does not exist.
    pub fn numbers<'a>(&self, names: impl IntoIterator<Item = &'a String>) -> Option<Vec<usize>> {
        names.into_iter().map(|name| self.number(name)).collect()
    }

    pub fn state(&self, number: usize) -> Option<&State> {
        self.states.get(number)
    }
}
