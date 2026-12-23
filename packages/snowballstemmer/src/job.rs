//! One object that the Rust code may stem for: its checks, its variables and its attributes.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyInt, PyString, PyType};
use pyo3::{PyTraverseError, PyVisit};

use crate::language::Language;
use crate::machine::Machine;
use crate::watch::{Snapshot, Tables};

/// The largest value of an `I_` attribute the Rust code takes over.
const MOST: i64 = 1 << 30;
/// The attributes every stemmer has, in the order `set_current` sets them.
pub const COMMON: [&str; 6] = ["current", "cursor", "limit", "limit_backward", "bra", "ket"];

pub struct Stemmer {
    pub class: Py<PyType>,
    pub language: &'static Language,
    pub names: Snapshot,
    pub module: Snapshot,
    pub tables: Tables,
    /// The names of the attributes the object may have, of which the last are the variables.
    pub state: Vec<Py<PyString>>,
}

pub struct Library {
    pub base: Snapshot,
    /// The class of the entries of the tables, and the module of the base class.
    pub others: [Snapshot; 2],
    pub stemmers: Vec<Stemmer>,
}

impl Stemmer {
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.class)?;
        self.names.traverse(visit)?;
        self.module.traverse(visit)?;
        self.tables.traverse(visit)
    }
}

/// One object that the Rust code may stem for.
pub struct Job<'a, 'py> {
    pub library: &'a Library,
    pub stemmer: &'a Stemmer,
    pub attributes: Bound<'py, PyDict>,
}

impl<'py> Job<'_, 'py> {
    /// Whether neither the classes, the tables nor the object were changed.
    pub fn is_untouched(&self) -> PyResult<bool> {
        let py = self.attributes.py();
        let Stemmer {
            names,
            module,
            tables,
            ..
        } = self.stemmer;
        let [entries, base_module] = &self.library.others;
        for snapshot in [names, module, &self.library.base, entries, base_module] {
            if !snapshot.is_unchanged(py)? {
                return Ok(false);
            }
        }
        if !tables.is_unchanged(py)? {
            return Ok(false);
        }
        for (name, _) in self.attributes.iter() {
            if self.stemmer.state.iter().any(|known| name.is(known)) {
                continue;
            }
            let is_string = name.is_exact_instance_of::<PyString>();
            if !is_string || names.contains(&name)? || self.library.base.contains(&name)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// A machine with the variables of the object, or `None` if one of them is of an unexpected type.
    pub fn machine(&self) -> PyResult<Option<Machine>> {
        let py = self.attributes.py();
        let variables = self.stemmer.language.variables;
        let mut values = Vec::with_capacity(variables.len());
        for (&variable, name) in variables
            .iter()
            .zip(self.stemmer.state.iter().skip(COMMON.len()))
        {
            let name = name.bind(py).as_any();
            let value = match self.attributes.get_item(name)? {
                Some(value) => Some(value),
                None => self.stemmer.names.get(name)?,
            };
            let Some(value) = value else {
                return Ok(None);
            };
            let number = if variable.starts_with('B') {
                value
                    .cast_exact::<PyBool>()
                    .ok()
                    .map(|flag| i64::from(flag.is_true()))
            } else if value.is_exact_instance_of::<PyInt>() {
                value.extract::<i64>().ok()
            } else {
                None
            };
            match number {
                Some(number) if (-MOST..=MOST).contains(&number) => values.push(number as isize),
                _ => return Ok(None),
            }
        }
        Ok(Some(Machine::new(values)))
    }

    pub fn language(&self) -> &'static Language {
        self.stemmer.language
    }

    /// Leaves the object as the Python code would have left it.
    pub fn store(&self, machine: &Machine, current: &Bound<'py, PyAny>) -> PyResult<()> {
        let attributes = &self.attributes;
        let [
            text,
            cursor,
            limit,
            limit_backward,
            bra,
            ket,
            variables @ ..,
        ] = self.stemmer.state.as_slice()
        else {
            return Ok(());
        };
        attributes.set_item(text, current)?;
        attributes.set_item(cursor, machine.cursor)?;
        attributes.set_item(limit, machine.limit)?;
        attributes.set_item(limit_backward, machine.limit_backward)?;
        attributes.set_item(bra, machine.bra)?;
        attributes.set_item(ket, machine.ket)?;
        for (index, value) in machine.written() {
            let (Some(name), Some(variable)) = (
                variables.get(index),
                self.stemmer.language.variables.get(index),
            ) else {
                continue;
            };
            if variable.starts_with('B') {
                attributes.set_item(name, value != 0)?;
            } else {
                attributes.set_item(name, value)?;
            }
        }
        Ok(())
    }
}
