//! Writes C code. Whatever the original would not expect in a tree is left to it.
//!
//! The functions follow those of `c_generator.py`.

mod declarations;
mod expressions;
mod statements;
mod types;

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::{PyList, PyString};

use crate::guard::Checked;
use crate::library::Library;
use crate::stop::{Found, Stop, Watch, or_leave};
use crate::tree::{Class, Field};

/// More nodes than this inside of each other are left to the original, which stops at the limit of Python.
const DEEPEST: usize = 100;

/// A Python object that is a node of a known class.
#[derive(Clone, Debug)]
struct Node<'py> {
    object: Bound<'py, PyAny>,
    class: Class,
}

/// Collects the text.
pub struct Writer<'l> {
    library: &'l Library,
    checked: Checked,
    watch: Watch,
    pub text: String,
    /// `indent_level`.
    pub indent: i64,
    /// `reduce_parentheses`.
    is_short: bool,
    depth: usize,
    /// How deep a function may be: the first node, or a part of a file that is the first node.
    depth_of_functions: usize,
}

/// `str.rstrip()` for what comes after `start`.
fn trim_end(text: &mut String, start: usize) {
    let is_space = |last: char| last.is_whitespace() || matches!(last, '\x1c'..='\x1f');
    let rest = text.get(start..).unwrap_or_default();
    let length = rest.trim_end_matches(is_space).len();
    text.truncate(start + length);
}

impl<'l> Writer<'l> {
    pub fn new(library: &'l Library, indent: i64, is_short: bool) -> Self {
        Self {
            library,
            checked: Checked::default(),
            watch: Watch::default(),
            text: String::new(),
            indent,
            is_short,
            depth: 0,
            depth_of_functions: 1,
        }
    }

    /// Writes a node.
    pub fn node(&mut self, object: &Bound<'_, PyAny>) -> Found<()> {
        let node = self.known(object.clone())?;
        self.visit(&node)
    }

    fn known<'py>(&self, object: Bound<'py, PyAny>) -> Found<Node<'py>> {
        let class = self.library.class_of(&object, &self.checked)?;
        Ok(Node { object, class })
    }

    fn get<'py>(&self, node: &Node<'py>, field: Field) -> Found<Bound<'py, PyAny>> {
        let name = self.library.field(node.object.py(), field)?;
        or_leave(node.object.getattr(name))
    }

    /// The node that an attribute has.
    fn child<'py>(&self, node: &Node<'py>, field: Field) -> Found<Node<'py>> {
        self.known(self.get(node, field)?)
    }

    /// The node that an attribute has, or nothing if it is `None`.
    fn optional<'py>(&self, node: &Node<'py>, field: Field) -> Found<Option<Node<'py>>> {
        let object = self.get(node, field)?;
        if object.is_none() {
            return Ok(None);
        }
        self.known(object).map(Some)
    }

    /// The items of a list. `None` counts as an empty list.
    fn items<'py>(&self, node: &Node<'py>, field: Field) -> Found<Vec<Bound<'py, PyAny>>> {
        let object = self.get(node, field)?;
        if object.is_none() {
            return Ok(Vec::new());
        }
        let list = object.cast_exact::<PyList>();
        Ok(list.map_err(|_| Stop::NotMine)?.iter().collect())
    }

    /// The nodes of a list. `None` counts as an empty list.
    fn nodes<'py>(&self, node: &Node<'py>, field: Field) -> Found<Vec<Node<'py>>> {
        let items = self.items(node, field)?;
        items.into_iter().map(|item| self.known(item)).collect()
    }

    /// Leaves the work to the original if there is no list.
    fn need(&self, node: &Node<'_>, field: Field) -> Found<()> {
        match self.get(node, field)?.is_none() {
            true => Err(Stop::NotMine),
            false => Ok(()),
        }
    }

    /// The nodes of a list that has to be there.
    fn all<'py>(&self, node: &Node<'py>, field: Field) -> Found<Vec<Node<'py>>> {
        self.need(node, field)?;
        self.nodes(node, field)
    }

    /// Lets the original write C23 attributes.
    fn no_attributes(&self, node: &Node<'_>) -> Found<()> {
        match self.items(node, Field::Attributes)?.is_empty() {
            true => Ok(()),
            false => Err(Stop::NotMine),
        }
    }

    /// The text that an attribute has, or nothing if it is `None`.
    fn optional_text(&self, node: &Node<'_>, field: Field) -> Found<Option<String>> {
        let object = self.get(node, field)?;
        if object.is_none() {
            return Ok(None);
        }
        Ok(Some(text_of(&object)?.into_owned()))
    }

    /// Writes the text that an attribute has.
    fn put(&mut self, node: &Node<'_>, field: Field) -> Found<()> {
        let object = self.get(node, field)?;
        self.text.push_str(&text_of(&object)?);
        Ok(())
    }

    /// Writes the words of a list with spaces between them. Gives false if there are none.
    fn put_words(&mut self, node: &Node<'_>, field: Field) -> Found<bool> {
        let items = self.items(node, field)?;
        for (at, item) in items.iter().enumerate() {
            if at > 0 {
                self.text.push(' ');
            }
            self.text.push_str(&text_of(item)?);
        }
        Ok(!items.is_empty())
    }

    /// The same with a space at the end.
    fn put_words_before(&mut self, node: &Node<'_>, field: Field) -> Found<()> {
        if self.put_words(node, field)? {
            self.text.push(' ');
        }
        Ok(())
    }

    /// Writes the spaces at the start of a line.
    fn put_indent(&mut self, extra: i64) {
        for _ in 0..self.indent.saturating_add(extra) {
            self.text.push(' ');
        }
    }

    /// Writes nodes with commas between them.
    fn put_list(
        &mut self,
        nodes: &[Node<'_>],
        write: impl Fn(&mut Self, &Node<'_>) -> Found<()>,
    ) -> Found<()> {
        for (at, node) in nodes.iter().enumerate() {
            if at > 0 {
                self.text.push_str(", ");
            }
            write(self, node)?;
        }
        Ok(())
    }

    /// What `work` writes, as a text of its own.
    fn aside(&mut self, work: impl FnOnce(&mut Self) -> Found<()>) -> Found<String> {
        let before = std::mem::take(&mut self.text);
        work(self)?;
        Ok(std::mem::replace(&mut self.text, before))
    }

    fn visit(&mut self, node: &Node<'_>) -> Found<()> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(Stop::NotMine);
        }
        self.watch.step()?;
        if !self.statement(node)? && !self.expression(node)? {
            self.declaration(node)?;
        }
        self.depth -= 1;
        Ok(())
    }
}

fn text_of<'a>(object: &'a Bound<'_, PyAny>) -> Found<Cow<'a, str>> {
    let text = object.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    or_leave(text.to_cow())
}
