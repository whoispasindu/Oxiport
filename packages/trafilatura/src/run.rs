//! What all steps of an extraction share: the tree, the options and the calls back to Python.

use std::cell::Cell;
use std::rc::Rc;

use pyo3::call::PyCallArgs;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;

use crate::dom::{Dom, Id};
use crate::names::{Name, Set};
use crate::text;

/// What the extraction favours.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// Neither.
    Balanced,
    /// Less text, but the right one.
    Precision,
    /// More text.
    Recall,
}

/// The options that the steps need.
pub struct Options {
    /// Skip the other extractors.
    pub fast: bool,
    /// What the extraction favours.
    pub focus: Focus,
    /// Keep comments.
    pub comments: bool,
    /// Keep bold, italics and the like.
    pub formatting: bool,
    /// Keep links.
    pub links: bool,
    /// Keep images.
    pub images: bool,
    /// Keep tables.
    pub tables: bool,
    /// Skip texts that came up too often.
    pub deduplicate: bool,
    /// The length from which a text is long enough.
    pub min_extracted: i64,
    /// The address of the page.
    pub url: Option<String>,
}

/// An extraction.
pub struct Run<'a> {
    /// All trees.
    pub dom: Dom,
    /// The options.
    pub options: Options,
    /// The module with the Python functions that Rust calls.
    pub python: &'a Py<PyAny>,
    /// The bodies that lxml builds as HTML elements.
    pub html_bodies: Vec<Id>,
    failed: Cell<bool>,
    error: Cell<Option<PyErr>>,
}

/// Tags with text that is kept as markup inside a line.
pub const CONSUMING: Set = Set::of(&[Name::HI, Name::REF, Name::DEL]);
/// These tags and code.
pub const FORMATTABLE: Set = CONSUMING.with(Set::of(&[Name::CODE]));
/// These tags and images.
pub const CARRIED: Set = FORMATTABLE.with(Set::of(&[Name::GRAPHIC]));
/// The headings of HTML.
pub const HEADINGS: Set = Set::of(&[Name::H1, Name::H2, Name::H3, Name::H4, Name::H5, Name::H6]);

impl<'a> Run<'a> {
    /// Start an extraction.
    pub fn new(options: Options, python: &'a Py<PyAny>) -> Self {
        Run {
            dom: Dom::new(),
            options,
            python,
            html_bodies: Vec::new(),
            failed: Cell::new(false),
            error: Cell::new(None),
        }
    }

    /// Leave the whole extraction to the original code.
    pub fn fail(&self) {
        self.failed.set(true);
    }

    /// Whether the original code has to do the extraction.
    pub fn has_failed(&self) -> bool {
        self.failed.get()
    }

    /// An error that is not for the original code, like an interruption by the user.
    pub fn take_error(&self) -> Option<PyErr> {
        self.error.take()
    }

    /// Call a Python function, any error leaves the extraction to the original code.
    pub fn call<T>(&self, name: &str, arguments: impl for<'py> PyCallArgs<'py>) -> Option<T>
    where
        T: for<'x, 'py> FromPyObject<'x, 'py, Error = PyErr>,
    {
        if self.has_failed() {
            return None;
        }
        let answer = Python::attach(|py| {
            self.python
                .bind(py)
                .getattr(name)
                .and_then(|function| function.call1(arguments)?.extract())
        });
        match answer {
            Ok(answer) => Some(answer),
            Err(error) => {
                self.fail();
                if !Python::attach(|py| error.is_instance_of::<PyException>(py)) {
                    self.error.set(Some(error));
                }
                None
            }
        }
    }

    /// Whether the names of an element and its attributes mean the same in HTML and XML.
    pub fn has_plain_names(&self, id: Id) -> bool {
        let is_plain = |name| self.dom.names.is_plain(name);
        is_plain(self.dom.tag(id))
            && self
                .dom
                .attributes(id)
                .iter()
                .all(|item| is_plain(item.name))
    }

    /// Whether the options ask for precision.
    pub fn is_precise(&self) -> bool {
        self.options.focus == Focus::Precision
    }

    /// Whether the options ask for recall.
    pub fn is_recall(&self) -> bool {
        self.options.focus == Focus::Recall
    }

    /// Whether a length reaches `min_extracted_size` times a factor.
    pub fn is_enough(&self, len: usize, factor: i64) -> bool {
        len as i64 >= self.options.min_extracted.saturating_mul(factor)
    }

    /// `separates_inline`.
    pub fn separates_inline(&self, id: Id) -> bool {
        self.dom.tag(id) == Name::LB
            && self
                .dom
                .next(id)
                .is_some_and(|next| CARRIED.has(self.dom.tag(next)))
    }
}

/// `trim(text or "") or None`.
pub fn trimmed(text: Option<&Rc<str>>) -> Option<Rc<str>> {
    let text = text?;
    if text::is_trimmed(text) {
        return Some(text.clone()).filter(|text| !text.is_empty());
    }
    Some(text::trim(text))
        .filter(|text| !text.is_empty())
        .map(Rc::from)
}
