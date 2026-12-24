//! Makes `Token` objects. The class is unchanged, so its `__init__` can be left out.

use std::collections::HashMap;
use std::sync::Arc;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyString};

use crate::token::{Attr, Meta, Token};

struct Factory<'py> {
    class: Bound<'py, PyAny>,
    new: Bound<'py, PyAny>,
    /// The strings of references, by where their text is. Holding the text keeps the place taken.
    shared: HashMap<*const u8, (Arc<str>, Bound<'py, PyString>)>,
}

fn meta<'py>(py: Python<'py>, meta: &Meta) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new(py);
    match meta {
        Meta::None => {}
        Meta::Checked(checked) => out.set_item(intern!(py, "checked"), checked)?,
        Meta::Kind(kind) => out.set_item(intern!(py, "kind"), kind)?,
        Meta::Label(label) => out.set_item(intern!(py, "label"), label)?,
        Meta::Definition(found) => {
            out.set_item(intern!(py, "id"), &found.id)?;
            out.set_item(intern!(py, "title"), &found.title)?;
            out.set_item(intern!(py, "url"), &found.url)?;
            out.set_item(intern!(py, "label"), &found.label)?;
        }
    }
    Ok(out)
}

impl<'py> Factory<'py> {
    fn shared(&mut self, text: &Arc<str>) -> Bound<'py, PyString> {
        let py = self.class.py();
        if Arc::strong_count(text) == 1 {
            return PyString::new(py, text);
        }
        let entry = self.shared.entry(text.as_ptr());
        let (_, string) = entry.or_insert_with(|| (text.clone(), PyString::new(py, text)));
        string.clone()
    }

    fn attributes(&mut self, token: &Token) -> PyResult<Bound<'py, PyDict>> {
        let py = self.class.py();
        let attrs = PyDict::new(py);
        for (name, value) in &token.attrs {
            let name = PyString::intern(py, name);
            match value {
                Attr::Text(text) => attrs.set_item(name, text)?,
                Attr::Shared(text) => attrs.set_item(name, self.shared(text))?,
                Attr::Number(number) => attrs.set_item(name, number)?,
            }
        }
        Ok(attrs)
    }

    fn token(&mut self, token: Token) -> PyResult<Bound<'py, PyAny>> {
        let py = self.class.py();
        let object = self.new.call1((&self.class,))?;
        object.setattr(intern!(py, "type"), PyString::intern(py, token.kind))?;
        object.setattr(intern!(py, "tag"), PyString::intern(py, token.tag))?;
        object.setattr(intern!(py, "nesting"), token.nesting)?;
        object.setattr(intern!(py, "attrs"), self.attributes(&token)?)?;
        let map = token
            .map
            .map(|(a, b)| PyList::new(py, [a, b]))
            .transpose()?;
        object.setattr(intern!(py, "map"), map)?;
        object.setattr(intern!(py, "level"), token.level)?;
        object.setattr(intern!(py, "content"), &token.content)?;
        object.setattr(intern!(py, "markup"), &*token.markup)?;
        object.setattr(intern!(py, "info"), &*token.info)?;
        object.setattr(intern!(py, "meta"), meta(py, &token.meta)?)?;
        object.setattr(intern!(py, "block"), token.block)?;
        object.setattr(intern!(py, "hidden"), token.hidden)?;
        let children = token.children.map(|c| self.list(c)).transpose()?;
        object.setattr(intern!(py, "children"), children)?;
        Ok(object)
    }

    fn list(&mut self, tokens: Vec<Token>) -> PyResult<Bound<'py, PyList>> {
        let py = self.class.py();
        let objects = tokens
            .into_iter()
            .map(|token| self.token(token))
            .collect::<PyResult<Vec<_>>>()?;
        PyList::new(py, objects)
    }
}

pub fn token_list<'py>(
    class: &Bound<'py, PyAny>,
    tokens: Vec<Token>,
) -> PyResult<Bound<'py, PyList>> {
    static NEW: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let py = class.py();
    let new = match NEW.get(py) {
        Some(new) => new.bind(py).clone(),
        None => {
            let new = py
                .import("builtins")?
                .getattr("object")?
                .getattr("__new__")?;
            NEW.get_or_init(py, || new.clone().unbind());
            new
        }
    };
    let mut factory = Factory {
        class: class.clone(),
        new,
        shared: HashMap::new(),
    };
    factory.list(tokens)
}
