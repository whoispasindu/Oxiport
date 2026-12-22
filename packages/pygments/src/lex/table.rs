//! All states of a lexer class.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use pyo3::{PyTraverseError, PyVisit};

use super::action::{Action, Types};
use super::state::{Ready, State};

/// The processed rules of a lexer class.
#[pyclass(frozen, module = "oxiport_pygments._core")]
pub struct Table {
    /// The dictionary that the rules come from.
    pub source: Py<PyDict>,
    numbers: HashMap<String, usize>,
    names: Vec<String>,
    states: Vec<State>,
    /// Whether no rule needs a function in Python.
    pub is_pure: bool,
    /// Whether a rule has a function that is not known here.
    pub has_calls: bool,
}

/// Read the processed rules of a lexer class. Return None if only Python can run them.
#[pyfunction]
pub fn prepare(rules_of: &Bound<'_, PyDict>) -> PyResult<Option<Table>> {
    let mut table = Table {
        source: rules_of.clone().unbind(),
        numbers: HashMap::new(),
        names: Vec::new(),
        states: Vec::new(),
        is_pure: false,
        has_calls: false,
    };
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
    let has_calls = |state: &State| {
        let mut rules = state.rules.iter();
        rules.any(|ready| matches!(ready.action, Action::Call))
    };
    table.has_calls = table.states.iter().any(has_calls);
    Ok(Some(table))
}

#[pymethods]
impl Table {
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.traverse(&visit)
    }
}

impl Table {
    pub fn states(&self) -> impl Iterator<Item = &State> {
        self.states.iter()
    }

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
