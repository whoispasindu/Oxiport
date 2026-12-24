//! What the blocks of a document share, `state.env`.

use std::collections::HashMap;
use std::sync::Arc;

use crate::inline::Matcher;
use crate::shared::Shared;

/// A dictionary that keeps its order, like the one of Python.
#[derive(Clone, Debug)]
pub struct Dict<V> {
    places: HashMap<String, usize>,
    items: Vec<(String, V)>,
}

impl<V> Default for Dict<V> {
    fn default() -> Self {
        Self {
            places: HashMap::new(),
            items: Vec::new(),
        }
    }
}

impl<V> Dict<V> {
    pub fn get(&self, key: &str) -> Option<&V> {
        let place = *self.places.get(key)?;
        self.items.get(place).map(|(_, value)| value)
    }

    /// Changes a value, which stays in its place, or adds one at the end.
    pub fn set(&mut self, key: String, value: V) {
        match self.places.get(&key).and_then(|&at| self.items.get_mut(at)) {
            Some(item) => item.1 = value,
            None => {
                self.places.insert(key.clone(), self.items.len());
                self.items.push((key, value));
            }
        }
    }

    pub fn items(&self) -> &[(String, V)] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// The definition of a link.
#[derive(Debug)]
pub struct Reference {
    pub url: Shared,
    pub label: String,
    pub title: Option<Shared>,
}

/// The keys that Rust adds to `env`, in the order in which it did so.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    BlankLines,
    NoteTexts,
    NoteIndexes,
    Notes,
    Abbreviations,
    AbbreviationPattern,
    TocItems,
}

/// The blank lines of the text that was looked at last.
#[derive(Clone, Debug)]
pub struct BlankLines {
    /// The text, or nothing if it is the whole document.
    pub src: Option<String>,
    pub starts: Vec<usize>,
}

/// An entry of the table of contents.
#[derive(Debug)]
pub struct TocItem {
    pub level: usize,
    pub id: String,
    pub text: Result<String, pyo3::Py<pyo3::PyAny>>,
}

/// Definitions and footnotes.
#[derive(Debug, Default)]
pub struct Env {
    pub references: Dict<Arc<Reference>>,
    /// Whether somebody will look at the blank lines.
    pub is_wanted: bool,
    pub blank_lines: Option<Arc<BlankLines>>,
    pub note_texts: Dict<String>,
    /// The numbers of the footnotes that are in use, by their key.
    pub notes: Dict<usize>,
    pub abbreviations: Dict<Arc<Shared>>,
    pub matcher: Option<Matcher>,
    pub toc: Vec<TocItem>,
    pub keys: Vec<Key>,
}

impl Env {
    pub fn add_key(&mut self, key: Key) {
        if !self.keys.contains(&key) {
            self.keys.push(key);
        }
    }

    /// Gives a footnote its number.
    pub fn number(&mut self, key: &str) -> usize {
        if let Some(&number) = self.notes.get(key) {
            return number;
        }
        self.add_key(Key::NoteIndexes);
        self.add_key(Key::Notes);
        let number = self.notes.items().len() + 1;
        self.notes.set(key.to_owned(), number);
        number
    }
}
