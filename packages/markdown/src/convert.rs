//! Between the values of Rust and those of Python.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyString};

use crate::chars;
use crate::dict::Dict;
use crate::doc::{Doc, Stash};
use crate::footnotes::Notes;
use crate::plan::Plan;
use crate::run::{Checkpoint, Data, State, run};
use crate::steps::Toc;
use crate::tree::{Id, Kind, Text, Tree};

/// A finished tree that becomes an `Element` when somebody asks for it.
#[pyclass(frozen, module = "oxiport_markdown._core")]
pub struct Document {
    tree: Arc<Tree>,
}

#[pymethods]
impl Document {
    /// Makes the root with the classes for elements, atomic strings and evaluated text.
    fn element<'py>(
        &self,
        element: &Bound<'py, PyAny>,
        atomic: &Bound<'py, PyAny>,
        evaluated: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut builder = Builder {
            tree: &self.tree,
            element,
            atomic,
            evaluated,
            made: HashMap::new(),
        };
        builder.build(Tree::ROOT)
    }
}

struct Builder<'a, 'py> {
    tree: &'a Tree,
    element: &'a Bound<'py, PyAny>,
    atomic: &'a Bound<'py, PyAny>,
    evaluated: &'a Bound<'py, PyAny>,
    made: HashMap<Id, Bound<'py, PyAny>>,
}

impl<'py> Builder<'_, 'py> {
    fn build(&mut self, id: Id) -> PyResult<Bound<'py, PyAny>> {
        if let Some(made) = self.made.get(&id) {
            return Ok(made.clone());
        }
        let node = &self.tree[id];
        let attributes = PyDict::new(self.element.py());
        for (name, value) in &node.attributes {
            attributes.set_item(name.as_ref(), value)?;
        }
        let made = self.element.call1((node.tag.as_ref(), attributes))?;
        if let Some(text) = &node.text {
            made.setattr("text", self.text(text)?)?;
        }
        if let Some(tail) = &node.tail {
            made.setattr("tail", self.text(tail)?)?;
        }
        for &child in &node.children {
            made.call_method1("append", (self.build(child)?,))?;
        }
        self.made.insert(id, made.clone());
        Ok(made)
    }

    fn text(&self, text: &Text) -> PyResult<Bound<'py, PyAny>> {
        match text.kind {
            Kind::Plain => Ok(PyString::new(self.element.py(), &text.value).into_any()),
            Kind::Atomic => self.atomic.call1((&text.value,)),
            Kind::Evaluated => self.evaluated.call1((&text.value,)),
        }
    }
}

/// What a `Markdown` object remembers from earlier conversions.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Memory {
    position: usize,
    stashed: usize,
    blocks: Vec<String>,
    references: Vec<(String, (String, Option<String>))>,
    abbreviations: Vec<(String, String)>,
    prefix: Option<u64>,
    start: String,
    remainder: Option<(char, char)>,
}

impl Memory {
    /// Asks Python about all letters that the conversion can meet.
    fn prepare(&self, py: Python<'_>, text: &str) -> PyResult<()> {
        let references = self.references.iter().flat_map(|(name, (url, title))| {
            [name.as_str(), url, title.as_deref().unwrap_or_default()]
        });
        let abbreviations = self
            .abbreviations
            .iter()
            .flat_map(|(name, title)| [name.as_str(), title]);
        let mut texts = self.blocks.iter().map(String::as_str).chain([text]);
        let mut is_ascii = true;
        for text in texts.by_ref().chain(references).chain(abbreviations) {
            chars::prepare(py, text)?;
            is_ascii &= text.is_ascii();
        }
        if is_ascii {
            return Ok(());
        }
        chars::prepare_names(py)
    }
}

/// Runs a plan with the interpreter released.
pub fn run_plan<'py>(
    plan: &Plan,
    py: Python<'py>,
    text: &str,
    memory: Memory,
) -> PyResult<Bound<'py, PyAny>> {
    memory.prepare(py, text)?;
    let mut doc = Doc {
        tab: plan.tab,
        is_xhtml: plan.is_xhtml,
        escaped: plan.escaped.clone(),
        block_tags: Arc::clone(&plan.block_tags),
        stash: Stash {
            base: memory.stashed,
            given: memory.blocks.len(),
            blocks: memory.blocks,
        },
        notes: Notes {
            settings: plan.notes.clone(),
            ..Notes::default()
        },
        ..Doc::default()
    };
    doc.notes.settings.prefix = memory.prefix;
    for (name, value) in memory.references {
        doc.references.set(name, value);
    }
    for (name, title) in memory.abbreviations {
        doc.abbreviations.set(name, title);
    }
    let mut state = State {
        data: Data::Text(text.to_owned()),
        doc,
        position: memory.position,
        lines: None,
        start: memory.start,
        remainder: memory.remainder,
        tree: None,
        toc: None,
        checkpoint: None,
        error: OnceCell::new(),
    };
    let is_stuck = py.detach(|| run(plan, &mut state)).is_err();
    if let Some(error) = state.error.take() {
        return Err(error);
    }
    let found = match (is_stuck, state.checkpoint.take()) {
        (false, _) => result(py, state)?,
        (true, Some(checkpoint)) => unfinished(py, &state, &checkpoint)?,
        (true, None) => return Ok(state.position.into_pyobject(py)?.into_any()),
    };
    found.set_item("is_stuck", is_stuck)?;
    Ok(found.into_any())
}

/// What the preprocessors before the step that failed have done.
fn unfinished<'py>(
    py: Python<'py>,
    state: &State,
    checkpoint: &Checkpoint,
) -> PyResult<Bound<'py, PyDict>> {
    let found = PyDict::new(py);
    let stash = &state.doc.stash;
    found.set_item("position", checkpoint.position)?;
    found.set_item("stash", stash.blocks.get(stash.given..checkpoint.blocks))?;
    found.set_item("lines", &checkpoint.text)?;
    found.set_item("text", &checkpoint.text)?;
    Ok(found)
}

fn result(py: Python<'_>, state: State) -> PyResult<Bound<'_, PyDict>> {
    let found = PyDict::new(py);
    let doc = state.doc;
    found.set_item("position", state.position)?;
    found.set_item("stash", doc.stash.blocks.get(doc.stash.given..))?;
    found.set_item("lines", state.lines)?;
    found.set_item("start", state.start)?;
    found.set_item("remainder", state.remainder)?;
    let mut tree = state.tree;
    match state.data {
        Data::Text(text) => found.set_item("text", text)?,
        Data::Tree(unfinished) => {
            found.set_item("text", py.None())?;
            tree = Some(unfinished);
        }
    }
    if let Some(tree) = tree {
        found.set_item(
            "tree",
            Bound::new(
                py,
                Document {
                    tree: Arc::new(tree),
                },
            )?,
        )?;
        found.set_item("references", dict(py, &doc.references)?)?;
        found.set_item("abbreviations", dict(py, &doc.abbreviations)?)?;
        if doc.notes.texts.len() > 0 {
            found.set_item("notes", notes(py, &doc.notes)?)?;
        }
    }
    if let Some(toc) = state.toc {
        found.set_item("tokens", tokens(py, &toc, &toc.top)?)?;
        found.set_item("toc", toc.html)?;
    }
    Ok(found)
}

fn dict<'py, V>(py: Python<'py>, items: &Dict<V>) -> PyResult<Bound<'py, PyDict>>
where
    V: Clone + IntoPyObject<'py>,
{
    let made = PyDict::new(py);
    for (name, value) in items.iter() {
        made.set_item(name, value.clone())?;
    }
    Ok(made)
}

fn notes<'py>(py: Python<'py>, notes: &Notes) -> PyResult<Bound<'py, PyDict>> {
    let made = PyDict::new(py);
    made.set_item("footnotes", dict(py, &notes.texts)?)?;
    made.set_item(
        "footnote_order",
        notes.order.iter().map(|(id, ())| id).collect::<Vec<_>>(),
    )?;
    made.set_item("found_refs", dict(py, &notes.found)?)?;
    made.set_item("used_refs", PySet::new(py, &notes.used)?)?;
    made.set_item("last_refs", dict(py, &notes.last)?)?;
    Ok(made)
}

fn tokens<'py>(py: Python<'py>, toc: &Toc, entries: &[usize]) -> PyResult<Bound<'py, PyList>> {
    let list = PyList::empty(py);
    for entry in entries.iter().filter_map(|&index| toc.entries.get(index)) {
        let token = PyDict::new(py);
        token.set_item("level", entry.level)?;
        token.set_item("id", &entry.id)?;
        token.set_item("name", &entry.name)?;
        token.set_item("html", &entry.html)?;
        token.set_item("data-toc-label", &entry.label)?;
        token.set_item("children", tokens(py, toc, &entry.children)?)?;
        list.append(token)?;
    }
    Ok(list)
}
