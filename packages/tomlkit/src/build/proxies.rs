//! `OutOfOrderTableProxy`: a table whose parts stand in several places.

use std::collections::HashSet;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyTuple};

use super::{Builder, Made};
use crate::stop::Stop;
use crate::tree::{Entry, Item};

impl<'py> Builder<'_, 'py> {
    /// What the class gives for the places of a key in a container.
    pub(super) fn proxy(
        &mut self,
        source: usize,
        entry: &Entry,
        container: &Bound<'py, PyAny>,
        body: &Bound<'py, PyList>,
    ) -> Made<'py> {
        let py = self.py;
        let mut parts = Vec::with_capacity(entry.count());
        for place in entry.places() {
            let item = self.tree.container(source)?.body.get(place);
            if let Some(&(_, Item::Table(table))) = item {
                let table = self.tree.table(table)?.container;
                parts.push((table, body.get_item(place)?.get_item(1)?));
            }
        }
        if !self.is_simple(&parts)? {
            let places = PyTuple::new(py, entry.places().collect::<Vec<_>>())?;
            let class = self.library.proxy.bind(py);
            return Ok(class.call1((container, places))?);
        }
        self.simple_proxy(container, &parts)
    }

    /// Whether every key is in only one of the parts, so that there is nothing to join.
    fn is_simple(&self, parts: &[(usize, Bound<'py, PyAny>)]) -> Result<bool, Stop> {
        let mut known = HashSet::new();
        for &(part, _) in parts {
            for entry in &self.tree.container(part)?.entries {
                if entry.is_out_of_order() || !known.insert(&self.tree.key(entry.key)?.text) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn simple_proxy(
        &mut self,
        container: &Bound<'py, PyAny>,
        parts: &[(usize, Bound<'py, PyAny>)],
    ) -> Made<'py> {
        let (py, library) = (self.py, self.library);
        let made = self.blank(&library.new_dict, &library.proxy)?;
        let joined = self.blank(&library.new_dict, &library.container)?;
        let (dict, joined_dict) = (
            made.cast::<PyDict>().map_err(PyErr::from)?,
            joined.cast::<PyDict>().map_err(PyErr::from)?,
        );
        let (map, tables_map) = (PyDict::new(py), PyDict::new(py));
        let (body, tables, table_keys) = (PyList::empty(py), PyList::empty(py), PyList::empty(py));
        for (number, (part, table)) in parts.iter().enumerate() {
            tables.append(table)?;
            let source = self.tree.container(*part)?;
            let table_body = table.getattr(intern!(py, "_value"))?;
            let table_body = table_body.getattr(intern!(py, "_body"))?;
            let mut items = Vec::with_capacity(source.body.len());
            for (pair, (_, item)) in table_body.try_iter()?.zip(&source.body) {
                let pair = pair?;
                let (key, value) = (pair.get_item(0)?, pair.get_item(1)?);
                if !key.is_none() {
                    map.set_item(&key, body.len())?;
                    dict.set_item(key.getattr(intern!(py, "key"))?, &value)?;
                    if matches!(item, Item::Table(_) | Item::Aot(_)) {
                        table_keys.append(&key)?;
                    }
                }
                body.append((&key, &value))?;
                add_number(&tables_map, &key, number)?;
                items.push(value);
            }
            for entry in &source.entries {
                let key = self.key(entry.key)?.getattr(intern!(py, "key"))?;
                joined_dict.set_item(key, self.shown(source, entry, &items, usize::MAX)?)?;
            }
        }
        fill_joined(&joined, &map, &body, &table_keys)?;
        made.setattr(intern!(py, "_container"), container)?;
        made.setattr(intern!(py, "_internal_container"), joined)?;
        made.setattr(intern!(py, "_tables"), tables)?;
        made.setattr(intern!(py, "_tables_map"), tables_map)?;
        Ok(made)
    }
}

/// Notes that a key, or something without a key, is in one of the parts.
fn add_number(numbers: &Bound<'_, PyDict>, key: &Bound<'_, PyAny>, number: usize) -> PyResult<()> {
    let Some(known) = numbers.get_item(key)? else {
        return numbers.set_item(key, [number]);
    };
    if known.contains(number)? {
        return Ok(());
    }
    known.cast_into::<PyList>()?.append(number)
}

/// Gives the container with all parts its attributes.
fn fill_joined(
    joined: &Bound<'_, PyAny>,
    map: &Bound<'_, PyDict>,
    body: &Bound<'_, PyList>,
    table_keys: &Bound<'_, PyList>,
) -> PyResult<()> {
    let py = joined.py();
    joined.setattr(intern!(py, "_map"), map)?;
    joined.setattr(intern!(py, "_body"), body)?;
    joined.setattr(intern!(py, "_parsed"), true)?;
    joined.setattr(intern!(py, "_table_keys"), table_keys)?;
    joined.setattr(intern!(py, "_validation_cache"), PyDict::new(py))?;
    joined.setattr(intern!(py, "_out_of_order_keys"), PySet::empty(py)?)
}
