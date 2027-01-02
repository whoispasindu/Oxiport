//! Read exact Python nodes into postorder before formatting without the GIL.

mod buffer;
mod fields;
mod format;
mod quote;

use fields::{optional, valid};

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyString, PyTuple};

use crate::library::long;
use crate::names::Names;
use crate::stop::{Found, Stop::NotMine, Watch};
use crate::tree::{Field, Kind, Node};

#[derive(Default)]
struct Tree {
    nodes: Vec<Node>,
    strings: Vec<String>,
    size: usize,
    watch: Watch,
}

pub fn print(names: &Names, ast: &Bound<'_, PyAny>, depth: usize) -> Found<String> {
    let mut tree = Tree::default();
    tree.read(names, ast, 0)?;
    long(ast.py(), tree.size, move || format::document(tree, depth))
}

impl Tree {
    fn read(&mut self, names: &Names, obj: &Bound<'_, PyAny>, depth: usize) -> Found<usize> {
        if depth > 100 {
            return Err(NotMine);
        }
        self.watch.step()?;
        let py = obj.py();
        let kind = names.kind(obj)?;
        let class = names.class(kind)?;
        let dict = obj
            .getattr(pyo3::intern!(py, "__dict__"))
            .map_err(|_| NotMine)?;
        let dict = dict.cast_exact::<PyDict>().map_err(|_| NotMine)?;
        if dict.contains(pyo3::intern!(py, "kind"))? {
            return Err(NotMine);
        }
        let mut fields = Vec::with_capacity(class.fields.len());
        for (&key, name) in kind.fields().iter().zip(&class.fields) {
            let value = dict.get_item(name.bind(py))?.ok_or(NotMine)?;
            fields.push(self.field(names, kind, key, &value, depth + 1)?);
        }
        let index = self.nodes.len();
        self.nodes.push(Node {
            kind,
            start: 0,
            end: 0,
            fields,
        });
        self.size = self.size.saturating_add(32);
        Ok(index)
    }

    fn field(
        &mut self,
        names: &Names,
        kind: Kind,
        key: &str,
        obj: &Bound<'_, PyAny>,
        depth: usize,
    ) -> Found<Field> {
        if obj.is_none() {
            return if optional(kind, key) {
                Ok(Field::Absent)
            } else {
                Err(NotMine)
            };
        }
        match key {
            "block" | "repeatable" => boolean(obj),
            "operation" => operation(names, obj),
            "value" if kind == Kind::BooleanValue => boolean(obj),
            "value"
                if matches!(
                    kind,
                    Kind::Name
                        | Kind::StringValue
                        | Kind::IntValue
                        | Kind::FloatValue
                        | Kind::EnumValue
                ) =>
            {
                self.text(obj)
            }
            key if fields::sequence(key) => {
                if obj.cast_exact::<PyList>().is_err() && obj.cast_exact::<PyTuple>().is_err() {
                    return Err(NotMine);
                }
                let mut children = Vec::new();
                for child in obj.try_iter()? {
                    let child = child?;
                    children.push(self.child(names, kind, key, &child, depth)?);
                }
                Ok(Field::Many(children))
            }
            _ => Ok(Field::One(self.child(names, kind, key, obj, depth)?)),
        }
    }

    fn text(&mut self, obj: &Bound<'_, PyAny>) -> Found<Field> {
        let value = obj
            .cast_exact::<PyString>()
            .map_err(|_| NotMine)?
            .to_cow()
            .map_err(|_| NotMine)?
            .into_owned();
        self.size = self.size.saturating_add(value.len());
        let index = self.strings.len();
        self.strings.push(value);
        Ok(Field::Text(index))
    }

    fn child(
        &mut self,
        names: &Names,
        parent: Kind,
        key: &str,
        obj: &Bound<'_, PyAny>,
        depth: usize,
    ) -> Found<usize> {
        if !valid(parent, key, names.kind(obj)?) {
            return Err(NotMine);
        }
        self.read(names, obj, depth)
    }
}

fn boolean(obj: &Bound<'_, PyAny>) -> Found<Field> {
    Ok(Field::Flag(
        obj.cast_exact::<PyBool>().map_err(|_| NotMine)?.is_true(),
    ))
}

fn operation(names: &Names, obj: &Bound<'_, PyAny>) -> Found<Field> {
    for op in ["query", "mutation", "subscription"] {
        if obj.is(names.operations.get(op).ok_or(NotMine)?) {
            let value = obj
                .getattr(pyo3::intern!(obj.py(), "value"))
                .map_err(|_| NotMine)?;
            let value = value.cast_exact::<PyString>().map_err(|_| NotMine)?;
            if value.to_cow().map_err(|_| NotMine)? == op {
                return Ok(Field::Operation(op));
            }
        }
    }
    Err(NotMine)
}
