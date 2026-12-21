//! Writes Python objects as JSON5, and hands objects of other types to the original code.

use std::collections::HashSet;

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PySet, PyString, PyTuple, PyType};

use crate::depth;
use crate::quote::{is_bare_key, write_quoted};
use crate::settings::Writer;
use crate::text::{Text, value_error};

/// Writes one object.
pub struct Encoder<'a, 'py> {
    writer: &'a Writer,
    encode_other: &'a Bound<'py, PyAny>,
    /// The ids of the containers around the object being written.
    around: Vec<usize>,
    /// The same as a Python set, once it was needed.
    around_set: Option<Bound<'py, PySet>>,
    out: Text,
}

impl<'a, 'py> Encoder<'a, 'py> {
    /// Prepare to write an object inside the containers whose ids are in `seen`.
    pub fn new(
        writer: &'a Writer,
        seen: &Bound<'py, PySet>,
        encode_other: &'a Bound<'py, PyAny>,
    ) -> PyResult<Self> {
        let around = seen
            .iter()
            .map(|id| id.extract())
            .collect::<PyResult<_>>()?;
        Ok(Self {
            writer,
            encode_other,
            around,
            around_set: None,
            out: Text::default(),
        })
    }

    /// Return the text of `obj`.
    pub fn encode(
        mut self,
        obj: &Bound<'py, PyAny>,
        level: usize,
    ) -> PyResult<Bound<'py, PyString>> {
        self.value(obj, level)?;
        self.out.to_py(obj.py())
    }

    fn value(&mut self, obj: &Bound<'py, PyAny>, level: usize) -> PyResult<()> {
        if write_scalar(&mut self.out, self.writer, obj)? {
            return Ok(());
        }
        let is_dict = is_plain_dict(obj)?;
        let is_array =
            obj.is_exact_instance_of::<PyList>() || obj.is_exact_instance_of::<PyTuple>();
        let levels = depth::enter(depth::CONTAINER);
        if levels.is_none() || !(is_dict || is_array) {
            let text = self.other(obj, level, false)?;
            return self.out.push_py(&text);
        }

        let id = obj.as_ptr() as usize;
        if self.writer.switches.check_circular && self.around.contains(&id) {
            return Err(PyValueError::new_err("Circular reference detected."));
        }
        self.around.push(id);
        self.around_set = None;
        match (obj.is_empty()?, is_dict) {
            (true, true) => self.out.push_str("{}"),
            (true, false) => self.out.push_str("[]"),
            (false, true) => self.dict(obj, level + 1)?,
            (false, false) => self.array(obj, level + 1)?,
        }
        self.around.pop();
        self.around_set = None;
        Ok(())
    }

    fn array(&mut self, array: &Bound<'py, PyAny>, level: usize) -> PyResult<()> {
        self.out.push_char('[');
        self.new_line(level);
        for (index, item) in array.try_iter()?.enumerate() {
            if index > 0 {
                self.separator(level);
            }
            self.value(&item?, level)?;
        }
        self.close(']', level);
        Ok(())
    }

    fn dict(&mut self, dict: &Bound<'py, PyAny>, level: usize) -> PyResult<()> {
        let switches = &self.writer.switches;
        let keys = if switches.sort_keys {
            dict.py()
                .import("builtins")?
                .call_method1("sorted", (dict,))?
                .try_iter()?
        } else {
            dict.try_iter()?
        };
        let mut written = HashSet::new();
        let mut is_first = true;
        self.out.push_char('{');
        self.new_line(level);
        for key in keys {
            let key = key?;
            let Some(text) = self.key(&key, level)? else {
                continue;
            };
            if !is_first {
                self.separator(level);
            }
            is_first = false;
            self.out.push_text(&text);
            if !switches.allow_duplicate_keys && !written.insert(text) {
                return Err(value_error("duplicate key ", &key.repr()?, "")?);
            }
            self.out.push_str(&self.writer.kv_separator);
            self.value(&dict.get_item(&key)?, level)?;
        }
        self.close('}', level);
        Ok(())
    }

    /// The text of a key, or None if it is to be left out.
    fn key(&mut self, key: &Bound<'py, PyAny>, level: usize) -> PyResult<Option<Text>> {
        let mut text = Text::default();
        if let Ok(name) = key.cast_exact::<PyString>()
            && let Ok(name) = name.to_cow()
        {
            if !self.writer.switches.quote_keys && is_bare_key(&name)? {
                text.push_str(&name);
            } else {
                write_string(&mut text, self.writer, &name);
            }
            return Ok(Some(text));
        }
        text.push_char('"');
        if write_scalar(&mut text, self.writer, key)? {
            text.push_char('"');
            return Ok(Some(text));
        }
        let mut text = Text::default();
        match self.other(key, level, true) {
            Ok(other) => text.push_py(&other)?,
            Err(error)
                if self.writer.switches.skipkeys
                    && error.is_instance_of::<PyTypeError>(key.py()) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(error),
        }
        Ok(Some(text))
    }

    /// Let the original code write an object.
    fn other(
        &mut self,
        obj: &Bound<'py, PyAny>,
        level: usize,
        as_key: bool,
    ) -> PyResult<Bound<'py, PyString>> {
        let seen = match self.around_set.take() {
            Some(seen) => seen,
            None if self.writer.switches.check_circular => PySet::new(obj.py(), &self.around)?,
            None => PySet::empty(obj.py())?,
        };
        let text = self.encode_other.call1((obj, &seen, level, as_key))?;
        self.around_set = Some(seen);
        Ok(text.cast_into()?)
    }

    fn separator(&mut self, level: usize) {
        self.out.push_str(&self.writer.item_separator);
        self.new_line(level);
    }

    fn close(&mut self, bracket: char, level: usize) {
        if self.writer.indent.is_some() && self.writer.switches.trailing_commas {
            self.out.push_char(',');
        }
        self.new_line(level - 1);
        self.out.push_char(bracket);
    }

    fn new_line(&mut self, level: usize) {
        if let Some(unit) = &self.writer.indent {
            self.out.push_char('\n');
            (0..level).for_each(|_| self.out.push_str(unit));
        }
    }
}

/// Whether an object is a `dict`, an `OrderedDict` or a `defaultdict`, and not a subclass of one.
fn is_plain_dict(obj: &Bound<'_, PyAny>) -> PyResult<bool> {
    static ORDERED: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    static DEFAULT: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    if obj.is_exact_instance_of::<PyDict>() || !obj.is_instance_of::<PyDict>() {
        return Ok(obj.is_exact_instance_of::<PyDict>());
    }
    let py = obj.py();
    Ok(
        obj.is_exact_instance(ORDERED.import(py, "collections", "OrderedDict")?)
            || obj.is_exact_instance(DEFAULT.import(py, "collections", "defaultdict")?),
    )
}

/// Write a value that is not a container. Returns false if it is one, or needs the original code.
fn write_scalar(out: &mut Text, writer: &Writer, obj: &Bound<'_, PyAny>) -> PyResult<bool> {
    if let Ok(text) = obj.cast_exact::<PyString>() {
        let Ok(text) = text.to_cow() else {
            return Ok(false);
        };
        write_string(out, writer, &text);
    } else if let Ok(value) = obj.cast_exact::<PyBool>() {
        out.push_str(if value.is_true() { "true" } else { "false" });
    } else if obj.is_none() {
        out.push_str("null");
    } else if let Ok(number) = obj.cast_exact::<PyInt>() {
        match number.extract::<i64>() {
            Ok(number) => out.push_str(&number.to_string()),
            Err(_) => out.push_py(&number.repr()?)?,
        }
    } else if let Ok(number) = obj.cast_exact::<PyFloat>() {
        write_float(out, writer, number)?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

fn write_string(out: &mut Text, writer: &Writer, text: &str) {
    write_quoted(out, text, writer.quote_style, writer.switches.ensure_ascii);
}

fn write_float(out: &mut Text, writer: &Writer, number: &Bound<'_, PyFloat>) -> PyResult<()> {
    let value = number.value();
    if value.is_finite() {
        return out.push_py(&number.repr()?);
    }
    if !writer.switches.allow_nan {
        return Err(PyValueError::new_err(format!(
            "Illegal JSON5 value: {}",
            number.str()?
        )));
    }
    out.push_str(match value {
        f64::INFINITY => "Infinity",
        f64::NEG_INFINITY => "-Infinity",
        _ => "NaN",
    });
    Ok(())
}
