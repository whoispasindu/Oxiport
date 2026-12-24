//! Makes the Python objects for a tree.

use std::collections::HashMap;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyString};

use crate::guard::Checked;
use crate::library::Library;
use crate::stop::{Found, Stop, Watch};
use crate::tree::{ListId, NodeId, PlaceId, Tree, Value};

type Any<'py> = Bound<'py, PyAny>;

/// The objects that are made so far. The same number always gets the same object.
pub struct Builder<'l, 's, 'py> {
    py: Python<'py>,
    library: &'l Library,
    tree: &'l Tree<'s>,
    /// The names of the files.
    files: &'l [Any<'py>],
    nodes: Vec<Option<Any<'py>>>,
    lists: Vec<Option<Any<'py>>>,
    places: Vec<Option<Any<'py>>>,
    texts: HashMap<&'l str, Any<'py>>,
    /// Nodes that have no attributes yet.
    open: Vec<NodeId>,
    checked: Checked,
}

/// Keeps an object for its number.
fn keep<'py>(all: &mut [Option<Any<'py>>], at: usize, made: &Any<'py>) -> Found<()> {
    *all.get_mut(at).ok_or(Stop::NotMine)? = Some(made.clone());
    Ok(())
}

impl<'l, 's, 'py> Builder<'l, 's, 'py> {
    pub fn new(
        py: Python<'py>,
        library: &'l Library,
        tree: &'l Tree<'s>,
        files: &'l [Any<'py>],
    ) -> Self {
        let (nodes, lists, places) = tree.counts();
        Self {
            py,
            library,
            tree,
            files,
            nodes: vec![None; nodes],
            lists: vec![None; lists],
            places: vec![None; places],
            texts: HashMap::new(),
            open: Vec::new(),
            checked: Checked::default(),
        }
    }

    /// Makes a node and everything under it.
    pub fn run(&mut self, root: NodeId, watch: &mut Watch) -> Found<Any<'py>> {
        let made = self.node(root)?;
        while let Some(id) = self.open.pop() {
            watch.step()?;
            let object = self.node(id)?;
            let node = self.tree.look(id)?;
            for (field, value) in node.class.fields().iter().zip(self.tree.values(node)?) {
                let value = self.value(*value)?;
                object.setattr(self.library.field(self.py, *field)?, value)?;
            }
            let place = match node.place {
                Some(place) => self.place(place)?,
                None => self.py.None().into_bound(self.py),
            };
            object.setattr(intern!(self.py, "coord"), place)?;
        }
        Ok(made)
    }

    fn node(&mut self, id: NodeId) -> Found<Any<'py>> {
        if let Some(Some(made)) = self.nodes.get(id.0) {
            return Ok(made.clone());
        }
        let class = self.tree.class(id)?;
        let made = self.library.blank(self.py, class, &self.checked)?;
        keep(&mut self.nodes, id.0, &made)?;
        self.open.push(id);
        Ok(made)
    }

    fn list(&mut self, id: ListId) -> Found<Any<'py>> {
        if let Some(Some(made)) = self.lists.get(id.0) {
            return Ok(made.clone());
        }
        let items = self.tree.items(id)?;
        let items: Vec<_> = items
            .iter()
            .map(|item| self.value(*item))
            .collect::<Found<_>>()?;
        let made = PyList::new(self.py, items)?.into_any();
        keep(&mut self.lists, id.0, &made)?;
        Ok(made)
    }

    fn place(&mut self, id: PlaceId) -> Found<Any<'py>> {
        if let Some(Some(made)) = self.places.get(id.0) {
            return Ok(made.clone());
        }
        let place = self.tree.at(id)?;
        let made = self.library.blank_place(self.py)?;
        let file = self.files.get(place.file).ok_or(Stop::NotMine)?;
        made.setattr(intern!(self.py, "file"), file)?;
        made.setattr(intern!(self.py, "line"), place.line)?;
        made.setattr(intern!(self.py, "column"), place.column)?;
        keep(&mut self.places, id.0, &made)?;
        Ok(made)
    }

    fn value(&mut self, value: Value<'s>) -> Found<Any<'py>> {
        match value {
            Value::None => Ok(self.py.None().into_bound(self.py)),
            Value::Node(id) => self.node(id),
            Value::List(id) => self.list(id),
            Value::Text(text) => Ok(self.text(text)),
            Value::Made(id) => Ok(PyString::new(self.py, self.tree.made(id)?).into_any()),
        }
    }

    fn text(&mut self, text: &'s str) -> Any<'py>
    where
        's: 'l,
    {
        let make = || PyString::new(self.py, text).into_any();
        self.texts.entry(text).or_insert_with(make).clone()
    }
}
