//! A document while it is read: the same tables, keys and maps that the original builds from Python objects.
//!
//! Things are kept in lists and refer to each other by their position there.

mod append;
mod check;

use std::borrow::Cow;
use std::collections::HashMap;

use pyo3::PyErr;

use crate::stop::Watch;

/// The document needs the original Python code: it has an error, or something rare.
#[derive(Clone, Copy, Debug)]
pub struct NotMine;

/// What each step of the work gives.
pub type Done<T> = Result<T, NotMine>;

/// The quotes of a key.
#[derive(Clone, Copy, Debug)]
pub enum KeyKind {
    Bare,
    Basic,
    Literal,
}

/// A part of a key, `SingleKey`.
#[derive(Clone, Debug)]
pub struct Key<'a> {
    pub text: Cow<'a, str>,
    pub original: &'a str,
    pub kind: KeyKind,
    pub sep: &'a str,
    pub is_dotted: bool,
}

/// `Trivia`: what stands around a value.
#[derive(Clone, Debug)]
pub struct Trivia<'a> {
    pub indent: Cow<'a, str>,
    pub comment_ws: &'a str,
    pub comment: &'a str,
    pub trail: &'a str,
}

impl Default for Trivia<'_> {
    fn default() -> Self {
        Self {
            indent: Cow::Borrowed(""),
            comment_ws: "",
            comment: "",
            trail: "\n",
        }
    }
}

/// The quotes of a string.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quotes {
    Basic,
    LongBasic,
    Literal,
    LongLiteral,
}

/// The value of an integer.
#[derive(Clone, Debug)]
pub enum Number {
    Small(i64),
    /// Digits and the base, for Python to read.
    Big(String, u32),
}

/// What a value is.
#[derive(Clone, Debug)]
pub enum Kind<'a> {
    String(Quotes, Cow<'a, str>, &'a str),
    Integer(Number, &'a str),
    Float(f64, &'a str),
    Bool(bool),
    Date(&'a str),
    DateTime(&'a str),
    Time(&'a str),
    Array(Vec<Element<'a>>),
    Inline(usize),
}

/// A value with its trivia.
#[derive(Clone, Debug)]
pub struct Value<'a> {
    pub kind: Kind<'a>,
    pub trivia: Trivia<'a>,
}

/// What stands in an array.
#[derive(Clone, Debug)]
pub enum Element<'a> {
    Space(&'a str),
    Comment(Trivia<'a>),
    Value(Value<'a>),
}

/// What stands in a container.
#[derive(Clone, Copy, Debug)]
pub enum Item<'a> {
    Space(&'a str),
    Comment(usize),
    Value(usize),
    Table(usize),
    Aot(usize),
}

/// `Table`.
#[derive(Clone, Debug)]
pub struct Table<'a> {
    pub container: usize,
    pub trivia: Trivia<'a>,
    pub is_aot_element: bool,
    pub is_super: bool,
    pub name: Option<Cow<'a, str>>,
    pub display_name: Option<&'a str>,
}

/// `AoT`.
#[derive(Clone, Debug)]
pub struct Aot<'a> {
    pub tables: Vec<usize>,
    pub indent: Cow<'a, str>,
    pub name: Option<Cow<'a, str>>,
}

/// Where a key stands in a container.
#[derive(Clone, Debug)]
pub struct Entry {
    pub key: usize,
    /// The first place in the body.
    pub first: usize,
    /// The other places of a table that is out of order.
    pub others: Vec<usize>,
    /// How many tables an array of tables had when it came in.
    pub shown: usize,
}

impl Entry {
    pub fn last(&self) -> usize {
        self.others.last().copied().unwrap_or(self.first)
    }

    pub fn count(&self) -> usize {
        self.others.len() + 1
    }

    pub fn is_out_of_order(&self) -> bool {
        !self.others.is_empty()
    }

    pub fn places(&self) -> impl Iterator<Item = usize> {
        self.places_from(0)
    }

    /// The places without the first ones.
    fn places_from(&self, count: usize) -> impl Iterator<Item = usize> {
        let first = (count == 0).then_some(self.first);
        let others = self.others.get(count.saturating_sub(1)..);
        first
            .into_iter()
            .chain(others.unwrap_or_default().iter().copied())
    }
}

/// `Container`.
#[derive(Clone, Debug, Default)]
pub struct Container<'a> {
    pub body: Vec<(Option<usize>, Item<'a>)>,
    pub entries: Vec<Entry>,
    places: HashMap<Cow<'a, str>, usize>,
    pub table_keys: Vec<usize>,
    pub out_of_order: Vec<usize>,
    /// For a key that is out of order, how many of its tables were checked, and the container with copies of them.
    checked: HashMap<Cow<'a, str>, (usize, usize)>,
}

/// All parts of a document.
#[derive(Debug, Default)]
pub struct Tree<'a> {
    pub keys: Vec<Key<'a>>,
    pub comments: Vec<Trivia<'a>>,
    pub values: Vec<Value<'a>>,
    pub tables: Vec<Table<'a>>,
    pub aots: Vec<Aot<'a>>,
    pub containers: Vec<Container<'a>>,
    watch: Watch,
    /// The error that ended the work, which is Ctrl+C.
    pub raised: Option<PyErr>,
}

fn add<T>(list: &mut Vec<T>, item: T) -> usize {
    list.push(item);
    list.len() - 1
}

impl<'a> Tree<'a> {
    /// Looks for Ctrl+C from time to time.
    pub fn step(&mut self) -> Done<()> {
        self.watch.step_detached().map_err(|error| {
            self.raised = Some(error);
            NotMine
        })
    }

    pub fn add_key(&mut self, key: Key<'a>) -> usize {
        add(&mut self.keys, key)
    }

    pub fn add_comment(&mut self, trivia: Trivia<'a>) -> Item<'a> {
        Item::Comment(add(&mut self.comments, trivia))
    }

    pub fn add_value(&mut self, value: Value<'a>) -> Item<'a> {
        Item::Value(add(&mut self.values, value))
    }

    pub fn add_table(&mut self, table: Table<'a>) -> usize {
        add(&mut self.tables, table)
    }

    pub fn add_aot(&mut self, tables: Vec<usize>, name: Option<Cow<'a, str>>) -> Item<'a> {
        let indent = Cow::Borrowed("");
        Item::Aot(add(
            &mut self.aots,
            Aot {
                tables,
                indent,
                name,
            },
        ))
    }

    pub fn add_container(&mut self) -> usize {
        add(&mut self.containers, Container::default())
    }

    pub fn key(&self, at: usize) -> Done<&Key<'a>> {
        self.keys.get(at).ok_or(NotMine)
    }

    pub fn key_mut(&mut self, at: usize) -> Done<&mut Key<'a>> {
        self.keys.get_mut(at).ok_or(NotMine)
    }

    pub fn table(&self, at: usize) -> Done<&Table<'a>> {
        self.tables.get(at).ok_or(NotMine)
    }

    pub fn aot(&self, at: usize) -> Done<&Aot<'a>> {
        self.aots.get(at).ok_or(NotMine)
    }

    pub fn container(&self, at: usize) -> Done<&Container<'a>> {
        self.containers.get(at).ok_or(NotMine)
    }

    fn container_mut(&mut self, at: usize) -> Done<&mut Container<'a>> {
        self.containers.get_mut(at).ok_or(NotMine)
    }

    /// What stands last in a container.
    pub fn last_item(&mut self, container: usize) -> Done<Option<&mut Item<'a>>> {
        let last = self.container_mut(container)?.body.last_mut();
        Ok(last.map(|(_, item)| item))
    }

    /// What stands at a place in the body of a container.
    fn at(&self, container: usize, place: usize) -> Done<(Option<usize>, Item<'a>)> {
        let container = self.container(container)?;
        container.body.get(place).copied().ok_or(NotMine)
    }

    /// The entry of a key in a container.
    fn entry(&self, container: usize, text: &str) -> Done<Option<&Entry>> {
        let container = self.container(container)?;
        Ok(match container.places.get(text) {
            Some(&place) => Some(container.entries.get(place).ok_or(NotMine)?),
            None => None,
        })
    }
}
