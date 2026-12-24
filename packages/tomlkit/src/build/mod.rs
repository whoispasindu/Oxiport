//! Makes the Python objects of a document.
//!
//! They get their attributes in the same order as in the original, without its constructors.

mod arrays;
mod containers;
mod proxies;
mod values;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::library::Library;
use crate::stop::{Stop, Watch};
use crate::tree::{Key, KeyKind, Tree, Trivia};

/// A Python object, or why there is none.
type Made<'py> = Result<Bound<'py, PyAny>, Stop>;

struct Builder<'t, 'py> {
    py: Python<'py>,
    library: &'t Library,
    tree: &'t Tree<'t>,
    /// The keys that were needed so far.
    keys: Vec<Option<Bound<'py, PyAny>>>,
    watch: Watch,
}

/// Makes a `TOMLDocument`.
pub fn document<'py>(
    py: Python<'py>,
    library: &Library,
    tree: &Tree<'_>,
    root: usize,
) -> Made<'py> {
    let is_odd = tree
        .containers
        .iter()
        .any(|container| !container.out_of_order.is_empty());
    let mut builder = Builder {
        py,
        library,
        tree,
        keys: vec![None; tree.keys.len()],
        watch: Watch::default(),
    };
    let document = builder.container(root, &library.document, is_odd)?;
    if is_odd {
        document.call_method1(intern!(py, "parsing"), (false,))?;
    }
    Ok(document)
}

impl<'py> Builder<'_, 'py> {
    /// An object without attributes, made by `__new__` of one of the classes in Python itself.
    fn blank(&self, new: &Py<PyAny>, class: &Py<PyAny>) -> PyResult<Bound<'py, PyAny>> {
        new.bind(self.py).call1((class,))
    }

    fn text(&self, text: &str) -> Bound<'py, PyString> {
        PyString::new(self.py, text)
    }

    fn trivia(&self, trivia: &Trivia<'_>) -> Made<'py> {
        let py = self.py;
        let made = self.blank(&self.library.new_object, &self.library.trivia)?;
        made.setattr(intern!(py, "indent"), self.text(&trivia.indent))?;
        made.setattr(intern!(py, "comment_ws"), self.text(trivia.comment_ws))?;
        made.setattr(intern!(py, "comment"), self.text(trivia.comment))?;
        made.setattr(intern!(py, "trail"), self.text(trivia.trail))?;
        Ok(made)
    }

    fn key(&mut self, at: usize) -> Made<'py> {
        let place = self.keys.get_mut(at).ok_or(Stop::NotMine)?;
        if let Some(key) = place {
            return Ok(key.clone());
        }
        let made = self.new_key(self.tree.key(at)?)?;
        if let Some(place) = self.keys.get_mut(at) {
            *place = Some(made.clone());
        }
        Ok(made)
    }

    fn new_key(&self, key: &Key<'_>) -> PyResult<Bound<'py, PyAny>> {
        let (py, library) = (self.py, self.library);
        let kind = match key.kind {
            KeyKind::Bare => &library.key_bare,
            KeyKind::Basic => &library.key_basic,
            KeyKind::Literal => &library.key_literal,
        };
        let made = self.blank(&library.new_object, &library.key)?;
        made.setattr(intern!(py, "t"), kind)?;
        made.setattr(intern!(py, "sep"), self.text(key.sep))?;
        made.setattr(intern!(py, "key"), self.text(&key.text))?;
        made.setattr(intern!(py, "_original"), self.text(key.original))?;
        made.setattr(intern!(py, "_keys"), [&made])?;
        made.setattr(intern!(py, "_dotted"), key.is_dotted)?;
        Ok(made)
    }
}
