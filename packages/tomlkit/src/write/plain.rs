//! `item(data).as_string()` for dictionaries, lists and values of Python itself.
//!
//! The original makes a table with all its white space for this. The result is always the same few forms.

use std::fmt::Write;

use pyo3::prelude::*;
use pyo3::types::{
    PyBool, PyDate, PyDateTime, PyDict, PyFloat, PyInt, PyList, PyString, PyTime, PyTuple,
};

use super::MOST_DEEP;
use crate::library::Library;
use crate::stop::{Stop, Watch};

/// What a table has under a key.
enum Entry {
    Value(String),
    Table(Table),
    Tables(Vec<Table>),
}

/// A table, and whether an empty line comes before it.
#[derive(Default)]
struct Table {
    is_apart: bool,
    entries: Vec<(String, Entry)>,
}

impl Table {
    /// Whether it needs no line of its own, because it has only other tables.
    fn is_super(&self) -> bool {
        let is_value = |(_, entry): &(String, Entry)| matches!(entry, Entry::Value(_));
        !self.entries.is_empty() && !self.entries.iter().any(is_value)
    }

    /// `Container.append`: values go before the tables, and tables get an empty line before them.
    fn add(&mut self, key: String, mut entry: Entry) {
        let mut place = self.entries.len();
        match &mut entry {
            Entry::Table(table) => table.is_apart = place > 0,
            Entry::Tables(tables) => {
                if let Some(first) = tables.first_mut() {
                    first.is_apart = place > 0;
                }
            }
            Entry::Value(_) => {
                let is_value = |(_, entry): &(String, Entry)| matches!(entry, Entry::Value(_));
                place = self
                    .entries
                    .iter()
                    .take_while(|entry| is_value(entry))
                    .count();
                if let Some((_, Entry::Table(table))) = self.entries.get_mut(place) {
                    table.is_apart = true;
                }
            }
        }
        self.entries.insert(place, (key, entry));
    }

    fn write(&self, name: &str, brackets: (&str, &str), made: &mut String) {
        if self.is_apart {
            made.push('\n');
        }
        if brackets.0 != "[" || !self.is_super() {
            for part in [brackets.0, name, brackets.1, "\n"] {
                made.push_str(part);
            }
        }
        self.write_entries(Some(name), made);
    }

    fn write_entries(&self, name: Option<&str>, made: &mut String) {
        for (key, entry) in &self.entries {
            let full = || match name {
                Some(name) => format!("{name}.{key}"),
                None => key.clone(),
            };
            match entry {
                Entry::Value(value) => {
                    for part in [key, " = ", value, "\n"] {
                        made.push_str(part);
                    }
                }
                Entry::Table(table) => table.write(&full(), ("[", "]"), made),
                Entry::Tables(tables) => {
                    let name = full();
                    for table in tables {
                        table.write(&name, ("[[", "]]"), made);
                    }
                }
            }
        }
    }
}

/// Where a value is, which decides what a dictionary becomes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Parent {
    Table,
    Array,
    InlineTable,
}

struct Writer<'l, 'py> {
    py: Python<'py>,
    library: &'l Library,
    watch: Watch,
}

/// Writes a dictionary.
pub fn table(library: &Library, data: &Bound<'_, PyDict>, is_sorted: bool) -> Result<String, Stop> {
    let mut writer = Writer {
        py: data.py(),
        library,
        watch: Watch::default(),
    };
    let table = writer.table(data, is_sorted, false, 0)?;
    let mut made = String::new();
    table.write_entries(None, &mut made);
    Ok(made)
}

type Pairs<'py> = Vec<(String, Bound<'py, PyAny>)>;

impl<'py> Writer<'_, 'py> {
    /// The items of a dictionary in the order in which the original adds them.
    fn pairs(
        &mut self,
        data: &Bound<'py, PyDict>,
        is_sorted: bool,
        tables_last: bool,
    ) -> Result<Pairs<'py>, Stop> {
        let mut pairs = Vec::with_capacity(data.len());
        for pair in data.items() {
            self.watch.step(self.py)?;
            let (key, value): (Bound<'py, PyAny>, Bound<'py, PyAny>) = pair.extract()?;
            pairs.push((text(&key)?, value));
        }
        let is_table =
            |value: &Bound<'py, PyAny>| tables_last && value.is_exact_instance_of::<PyDict>();
        if is_sorted {
            pairs.sort_by(|one, other| {
                let one_key = (is_table(&one.1), &one.0);
                one_key.cmp(&(is_table(&other.1), &other.0))
            });
        } else {
            pairs.sort_by_key(|(_, value)| is_table(value));
        }
        Ok(pairs)
    }

    fn table(
        &mut self,
        data: &Bound<'py, PyDict>,
        is_sorted: bool,
        is_element: bool,
        depth: usize,
    ) -> Result<Table, Stop> {
        let mut table = Table::default();
        for (key, value) in self.pairs(data, is_sorted, is_sorted || is_element)? {
            let entry = self.entry(&value, is_sorted, depth)?;
            table.add(shown_key(&key), entry);
        }
        Ok(table)
    }

    fn entry(
        &mut self,
        value: &Bound<'py, PyAny>,
        is_sorted: bool,
        depth: usize,
    ) -> Result<Entry, Stop> {
        if depth >= MOST_DEEP {
            return Err(Stop::NotMine);
        }
        if let Ok(data) = value.cast_exact::<PyDict>() {
            return Ok(Entry::Table(self.table(
                data,
                is_sorted,
                false,
                depth + 1,
            )?));
        }
        if let Some(list) = as_list(value)
            && !list.is_empty()
            && list
                .iter()
                .all(|item| item.is_exact_instance_of::<PyDict>())
        {
            let mut tables: Vec<Table> = Vec::with_capacity(list.len());
            for item in list {
                let data = item.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
                let mut table = self.table(data, is_sorted, true, depth + 1)?;
                table.is_apart = tables.last().is_some_and(|last| !last.entries.is_empty());
                tables.push(table);
            }
            return Ok(Entry::Tables(tables));
        }
        let mut made = String::new();
        self.value(value, Parent::Table, is_sorted, depth, &mut made)?;
        Ok(Entry::Value(made))
    }

    fn value(
        &mut self,
        value: &Bound<'py, PyAny>,
        parent: Parent,
        is_sorted: bool,
        depth: usize,
        made: &mut String,
    ) -> Result<(), Stop> {
        self.watch.step(self.py)?;
        if depth >= MOST_DEEP {
            return Err(Stop::NotMine);
        }
        if let Ok(value) = value.cast_exact::<PyString>() {
            push_quoted(&value.to_cow().map_err(|_| Stop::NotMine)?, made);
            return Ok(());
        }
        if let Ok(value) = value.cast_exact::<PyBool>() {
            made.push_str(if value.is_true() { "true" } else { "false" });
            return Ok(());
        }
        if value.is_exact_instance_of::<PyInt>() || value.is_exact_instance_of::<PyFloat>() {
            made.push_str(&value.str().map_err(|_| Stop::NotMine)?.to_cow()?);
            return Ok(());
        }
        if let Ok(data) = value.cast_exact::<PyDict>() {
            return self.inline_table(data, parent, is_sorted, depth + 1, made);
        }
        if let Some(list) = as_list(value) {
            return self.array(list, is_sorted, depth + 1, made);
        }
        if value.is_exact_instance_of::<PyDateTime>()
            || value.is_exact_instance_of::<PyDate>()
            || value.is_exact_instance_of::<PyTime>()
        {
            let item = self.library.item.bind(self.py).call1((value,))?;
            made.push_str(&text(&item.getattr("_raw")?)?);
            return Ok(());
        }
        Err(Stop::NotMine)
    }

    fn array(
        &mut self,
        list: Vec<Bound<'py, PyAny>>,
        is_sorted: bool,
        depth: usize,
        made: &mut String,
    ) -> Result<(), Stop> {
        made.push('[');
        for (place, item) in list.iter().enumerate() {
            if place > 0 {
                made.push_str(", ");
            }
            let is_sorted = is_sorted && item.is_exact_instance_of::<PyDict>();
            self.value(item, Parent::Array, is_sorted, depth, made)?;
        }
        made.push(']');
        Ok(())
    }

    fn inline_table(
        &mut self,
        data: &Bound<'py, PyDict>,
        parent: Parent,
        is_sorted: bool,
        depth: usize,
        made: &mut String,
    ) -> Result<(), Stop> {
        let is_new = parent == Parent::Array;
        made.push('{');
        for (place, (key, value)) in self
            .pairs(data, is_sorted, is_sorted && !is_new)?
            .iter()
            .enumerate()
        {
            if place > 0 {
                made.push_str(if is_new { ", " } else { "," });
            }
            made.push_str(&shown_key(key));
            made.push_str(" = ");
            self.value(value, Parent::InlineTable, is_sorted, depth, made)?;
        }
        made.push('}');
        Ok(())
    }
}

fn as_list<'py>(value: &Bound<'py, PyAny>) -> Option<Vec<Bound<'py, PyAny>>> {
    if let Ok(list) = value.cast_exact::<PyList>() {
        return Some(list.iter().collect());
    }
    let tuple = value.cast_exact::<PyTuple>().ok()?;
    Some(tuple.iter().collect())
}

fn text(value: &Bound<'_, PyAny>) -> Result<String, Stop> {
    let text = value.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    Ok(text.to_cow().map_err(|_| Stop::NotMine)?.into_owned())
}

/// The key as `SingleKey` writes it.
fn shown_key(key: &str) -> String {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_".contains(&byte);
    if !key.is_empty() && key.bytes().all(is_plain) {
        return key.to_owned();
    }
    let mut made = String::with_capacity(key.len() + 2);
    push_quoted(key, &mut made);
    made
}

/// Adds a string as `String.from_raw` writes it.
fn push_quoted(text: &str, made: &mut String) {
    made.push('"');
    for letter in text.chars() {
        match letter {
            '"' => made.push_str("\\\""),
            '\\' => made.push_str("\\\\"),
            '\n' => made.push_str("\\n"),
            '\t' => made.push_str("\\t"),
            '\r' => made.push_str("\\r"),
            '\u{8}' => made.push_str("\\b"),
            '\u{c}' => made.push_str("\\f"),
            '\0'..='\u{1f}' | '\u{7f}' => {
                let _ = write!(made, "\\u{:04x}", u32::from(letter));
            }
            _ => made.push(letter),
        }
    }
    made.push('"');
}
