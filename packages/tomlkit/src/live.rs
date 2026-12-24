//! Looks at the objects of a document, which a program may have changed.
//!
//! Only objects of the library's own classes with the usual attributes count. Anything else is for the original code.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyInt, PyList, PyString, PyTuple};

use crate::library::Library;
use crate::stop::Stop;

/// An object and what it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Aot,
    Array,
    Bool,
    Comment,
    InlineTable,
    /// A number, date or time, which keeps its text in `_raw`.
    Raw,
    Null,
    String,
    Table,
    Whitespace,
}

impl Library {
    /// The class of an item.
    pub fn class(&self, item: &Bound<'_, PyAny>) -> Result<Class, Stop> {
        let class = item.get_type();
        let known = [
            (&self.string, Class::String),
            (&self.whitespace, Class::Whitespace),
            (&self.integer, Class::Raw),
            (&self.array, Class::Array),
            (&self.table, Class::Table),
            (&self.inline_table, Class::InlineTable),
            (&self.bool, Class::Bool),
            (&self.comment, Class::Comment),
            (&self.aot, Class::Aot),
            (&self.float, Class::Raw),
            (&self.null, Class::Null),
            (&self.date_time, Class::Raw),
            (&self.date, Class::Raw),
            (&self.time, Class::Raw),
        ];
        let found = known.iter().find(|(known, _)| class.is(*known));
        found.map(|(_, class)| *class).ok_or(Stop::NotMine)
    }

    /// `_value` of a table, which has to be a usual container.
    pub fn inner<'py>(&self, table: &Bound<'py, PyAny>) -> Result<Bound<'py, PyAny>, Stop> {
        let inner = get(table, intern!(table.py(), "_value"))?;
        if inner.get_type().is(&self.container) {
            Ok(inner)
        } else {
            Err(Stop::NotMine)
        }
    }
}

/// An attribute.
pub fn get<'py>(
    item: &Bound<'py, PyAny>,
    name: &Bound<'py, PyString>,
) -> Result<Bound<'py, PyAny>, Stop> {
    Ok(item.getattr(name)?)
}

/// An attribute that has to be a usual string.
pub fn text<'py>(
    item: &Bound<'py, PyAny>,
    name: &Bound<'py, PyString>,
) -> Result<Bound<'py, PyString>, Stop> {
    exact(get(item, name)?)
}

/// An attribute that has to be a usual list.
pub fn list<'py>(
    item: &Bound<'py, PyAny>,
    name: &Bound<'py, PyString>,
) -> Result<Bound<'py, PyList>, Stop> {
    exact(get(item, name)?)
}

/// An attribute that has to be true or false.
pub fn flag(item: &Bound<'_, PyAny>, name: &Bound<'_, PyString>) -> Result<bool, Stop> {
    let value: Bound<'_, PyBool> = exact(get(item, name)?)?;
    Ok(value.is_true())
}

/// The object if it is of exactly this class of Python.
pub fn exact<'py, T: pyo3::type_object::PyTypeInfo>(
    item: Bound<'py, PyAny>,
) -> Result<Bound<'py, T>, Stop> {
    item.cast_into_exact().map_err(|_| Stop::NotMine)
}

/// A key and an item from the body of a container.
pub fn pair<'py>(entry: Bound<'py, PyAny>) -> Result<(Bound<'py, PyAny>, Bound<'py, PyAny>), Stop> {
    let entry: Bound<'py, PyTuple> = exact(entry)?;
    if entry.len() != 2 {
        return Err(Stop::NotMine);
    }
    Ok((entry.get_item(0)?, entry.get_item(1)?))
}

/// The keys of a container with their places in its body.
pub fn map<'py>(container: &Bound<'py, PyAny>) -> Result<Bound<'py, PyDict>, Stop> {
    exact(get(container, intern!(container.py(), "_map"))?)
}

/// A place in the body of a container.
pub fn place(value: Bound<'_, PyAny>) -> Result<usize, Stop> {
    let value: Bound<'_, PyInt> = exact(value)?;
    value.extract().map_err(|_| Stop::NotMine)
}
