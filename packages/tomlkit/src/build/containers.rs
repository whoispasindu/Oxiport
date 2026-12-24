//! Containers and the tables around them.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyTuple};

use super::{Builder, Made};
use crate::stop::Stop;
use crate::tree::{Container, Entry, Item, Kind, Trivia};

impl<'py> Builder<'_, 'py> {
    /// A `Container`, or the document.
    pub(super) fn container(&mut self, at: usize, class: &Py<PyAny>, is_parsed: bool) -> Made<'py> {
        let py = self.py;
        let tree = self.tree;
        let source = tree.container(at)?;
        let made = self.blank(&self.library.new_dict, class)?;
        let mut items = Vec::with_capacity(source.body.len());
        let body = PyList::empty(py);
        for &(key, item) in &source.body {
            self.watch.step(py)?;
            let key = key.map(|key| self.key(key)).transpose()?;
            let item = self.item(item, is_parsed)?;
            body.append((key, &item))?;
            items.push(item);
        }
        let dict = made.cast::<PyDict>().map_err(PyErr::from)?;
        let map = PyDict::new(py);
        for entry in &source.entries {
            let key = self.key(entry.key)?;
            let value = self.shown(source, entry, &items, entry.shown)?;
            dict.set_item(key.getattr(intern!(py, "key"))?, value)?;
            if entry.is_out_of_order() {
                map.set_item(key, PyTuple::new(py, entry.places().collect::<Vec<_>>())?)?;
            } else {
                map.set_item(key, entry.first)?;
            }
        }
        made.setattr(intern!(py, "_map"), map)?;
        made.setattr(intern!(py, "_body"), body)?;
        made.setattr(intern!(py, "_parsed"), is_parsed)?;
        self.add_notes(source, &made)?;
        Ok(made)
    }

    /// The attributes of a container that say something about its keys.
    fn add_notes(&mut self, source: &Container<'_>, made: &Bound<'py, PyAny>) -> Result<(), Stop> {
        let py = self.py;
        let table_keys = PyList::empty(py);
        for &key in &source.table_keys {
            table_keys.append(self.key(key)?)?;
        }
        let out_of_order = PySet::empty(py)?;
        for &key in &source.out_of_order {
            out_of_order.add(self.key(key)?)?;
        }
        made.setattr(intern!(py, "_table_keys"), table_keys)?;
        made.setattr(intern!(py, "_validation_cache"), PyDict::new(py))?;
        made.setattr(intern!(py, "_out_of_order_keys"), out_of_order)?;
        Ok(())
    }

    /// What the dictionary of a container has for a key: `item.value` at the time when the item came in. An array of
    /// tables had `count` tables then.
    pub(super) fn shown(
        &self,
        source: &Container<'_>,
        entry: &Entry,
        items: &[Bound<'py, PyAny>],
        count: usize,
    ) -> Made<'py> {
        let inner = intern!(self.py, "_value");
        let item = items.get(entry.last()).ok_or(Stop::NotMine)?;
        match source.body.get(entry.last()).ok_or(Stop::NotMine)?.1 {
            Item::Table(_) => Ok(item.getattr(inner)?),
            Item::Aot(_) => {
                let list = PyList::empty(self.py);
                let tables = item.cast::<PyList>().map_err(PyErr::from)?;
                for table in tables.iter().take(count) {
                    list.append(table.getattr(inner)?)?;
                }
                Ok(list.into_any())
            }
            Item::Value(value) => match self.tree.values.get(value).map(|value| &value.kind) {
                Some(Kind::Bool(_) | Kind::Inline(_)) => Ok(item.getattr(inner)?),
                _ => Ok(item.clone()),
            },
            _ => Err(Stop::NotMine),
        }
    }

    fn item(&mut self, item: Item<'_>, is_parsed: bool) -> Made<'py> {
        let tree = self.tree;
        match item {
            Item::Space(text) => self.space(text),
            Item::Comment(at) => self.comment(tree.comments.get(at).ok_or(Stop::NotMine)?),
            Item::Value(at) => self.value(tree.values.get(at).ok_or(Stop::NotMine)?),
            Item::Table(at) => self.table(at, is_parsed),
            Item::Aot(at) => self.aot(at, is_parsed),
        }
    }

    fn table(&mut self, at: usize, is_parsed: bool) -> Made<'py> {
        let (py, library) = (self.py, self.library);
        let source = self.tree.table(at)?;
        let container = self.container(source.container, &library.container, is_parsed)?;
        let made = self.blank(&library.new_dict, &library.table)?;
        self.fill_table(source.container, &container, &made)?;
        made.setattr(intern!(py, "_trivia"), self.trivia(&source.trivia)?)?;
        made.setattr(intern!(py, "_value"), container)?;
        made.setattr(intern!(py, "name"), &source.name)?;
        made.setattr(intern!(py, "display_name"), source.display_name)?;
        made.setattr(intern!(py, "_is_aot_element"), source.is_aot_element)?;
        made.setattr(intern!(py, "_is_super_table"), source.is_super)?;
        Ok(made)
    }

    /// Gives the dictionary of a table what `container[key]` gives.
    fn fill_table(
        &mut self,
        source: usize,
        container: &Bound<'py, PyAny>,
        made: &Bound<'py, PyAny>,
    ) -> Result<(), Stop> {
        let py = self.py;
        let tree = self.tree;
        let dict = made.cast::<PyDict>().map_err(PyErr::from)?;
        let body = container.getattr(intern!(py, "_body"))?;
        let body = body.cast_into::<PyList>().map_err(PyErr::from)?;
        let items = &tree.container(source)?.body;
        for entry in &tree.container(source)?.entries {
            let key = self.key(entry.key)?.getattr(intern!(py, "key"))?;
            if entry.is_out_of_order() {
                let proxy = self.proxy(source, entry, container, &body)?;
                dict.set_item(key, proxy)?;
                continue;
            }
            let item = body.get_item(entry.first)?.get_item(1)?;
            let is_bool = matches!(
                items.get(entry.first),
                Some(&(_, Item::Value(value)))
                    if matches!(tree.values.get(value).map(|value| &value.kind), Some(Kind::Bool(_)))
            );
            if is_bool {
                dict.set_item(key, item.getattr(intern!(py, "_value"))?)?;
            } else {
                dict.set_item(key, item)?;
            }
        }
        Ok(())
    }

    fn aot(&mut self, at: usize, is_parsed: bool) -> Made<'py> {
        let py = self.py;
        let source = self.tree.aot(at)?;
        let made = self.blank(&self.library.new_list, &self.library.aot)?;
        let list = made.cast::<PyList>().map_err(PyErr::from)?;
        let body = PyList::empty(py);
        for &table in &source.tables {
            self.watch.step(py)?;
            let table = self.table(table, is_parsed)?;
            list.append(&table)?;
            body.append(table)?;
        }
        let trivia = Trivia {
            indent: source.indent.clone(),
            trail: "",
            ..Trivia::default()
        };
        made.setattr(intern!(py, "name"), &source.name)?;
        made.setattr(intern!(py, "_body"), body)?;
        made.setattr(intern!(py, "_parsed"), true)?;
        made.setattr(intern!(py, "_trivia"), self.trivia(&trivia)?)?;
        Ok(made)
    }

    /// `InlineTable.__init__`. Its containers stay as they were while the document was read.
    pub(super) fn inline_table(&mut self, at: usize, trivia: Bound<'py, PyAny>) -> Made<'py> {
        let (py, library) = (self.py, self.library);
        let container = self.container(at, &library.container, true)?;
        let source = self.tree.container(at)?;
        for &key in &source.out_of_order {
            let check = intern!(py, "_validate_out_of_order_table");
            container.call_method1(check, (self.key(key)?,))?;
        }
        let made = self.blank(&library.new_dict, &library.inline_table)?;
        let dict = made.cast::<PyDict>().map_err(PyErr::from)?;
        let body = container.getattr(intern!(py, "_body"))?;
        for entry in &source.entries {
            let key = self.key(entry.key)?.getattr(intern!(py, "key"))?;
            dict.set_item(key, body.get_item(entry.last())?.get_item(1)?)?;
        }
        made.setattr(intern!(py, "_trivia"), trivia)?;
        made.setattr(intern!(py, "_value"), container)?;
        made.setattr(intern!(py, "_new"), false)?;
        Ok(made)
    }
}
