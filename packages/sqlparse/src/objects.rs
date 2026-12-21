//! Builds the Python objects of `oxiport_sqlparse.sql`.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyList, PyString};

use crate::tree::{Class, Id, ROOT, Tree};

/// The names of the Python classes, in the order of [`Class`].
const NAMES: [&str; 19] = [
    "Token",
    "Statement",
    "Identifier",
    "IdentifierList",
    "TypedLiteral",
    "Parenthesis",
    "SquareBrackets",
    "Assignment",
    "If",
    "For",
    "Comparison",
    "Comment",
    "Where",
    "Over",
    "Case",
    "Function",
    "Begin",
    "Operation",
    "Values",
];

/// Build the Python `Statement`.
pub fn statement<'py>(py: Python<'py>, tree: &Tree<'_>) -> PyResult<Bound<'py, PyAny>> {
    let builder = Builder {
        py,
        tree,
        classes: classes(py)?,
        new: object_new(py)?,
    };
    builder.object(ROOT, &py.None().into_bound(py))
}

struct Builder<'a, 'py> {
    py: Python<'py>,
    tree: &'a Tree<'a>,
    classes: &'a [Py<PyAny>],
    new: &'a Bound<'py, PyAny>,
}

impl<'py> Builder<'_, 'py> {
    fn object(&self, id: Id, parent: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = self.py;
        let node = self.tree.node(id);
        let is_group = node.class != Class::Token;
        let is_keyword = node.kind.is_keyword();
        let value = PyString::new(py, self.tree.value(id));
        let object = self.new.call1((self.class(node.class),))?;
        let normalized = if is_keyword {
            value.call_method0(intern!(py, "upper"))?
        } else if is_group && node.first_end != node.end {
            PyString::new(py, self.tree.first_value(id)).into_any()
        } else {
            value.clone().into_any()
        };
        object.setattr(intern!(py, "normalized"), normalized)?;
        object.setattr(intern!(py, "value"), value)?;
        object.setattr(intern!(py, "ttype"), node.kind.to_py(py)?)?;
        object.setattr(intern!(py, "parent"), parent)?;
        object.setattr(intern!(py, "is_group"), is_group)?;
        object.setattr(intern!(py, "is_keyword"), is_keyword)?;
        object.setattr(intern!(py, "is_whitespace"), node.kind.is_space())?;
        let is_newline = node.kind == crate::kind::Kind::Newline;
        object.setattr(intern!(py, "is_newline"), is_newline)?;
        if is_group {
            let children = node.children.iter().map(|&id| self.object(id, &object));
            let children = children.collect::<PyResult<Vec<_>>>()?;
            object.setattr(intern!(py, "tokens"), PyList::new(py, children)?)?;
        }
        Ok(object)
    }

    fn class(&self, class: Class) -> Option<&Py<PyAny>> {
        self.classes.get(class as usize)
    }
}

fn classes(py: Python<'_>) -> PyResult<&'static [Py<PyAny>]> {
    static CLASSES: PyOnceLock<Vec<Py<PyAny>>> = PyOnceLock::new();
    let classes = CLASSES.get_or_try_init(py, || {
        let module = py.import("oxiport_sqlparse.sql")?;
        let classes = NAMES.iter().map(|name| Ok(module.getattr(name)?.unbind()));
        classes.collect::<PyResult<_>>()
    })?;
    Ok(classes)
}

fn object_new(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static NEW: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let new = NEW.get_or_try_init(py, || {
        let object = py.import("builtins")?.getattr("object")?;
        Ok::<_, PyErr>(object.getattr("__new__")?.unbind())
    })?;
    Ok(new.bind(py))
}
