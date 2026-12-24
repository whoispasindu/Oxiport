//! `ParsedResult.parsed` as a Rust tree. Programs can change the dictionaries, so it is read anew every time.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PySlice, PyString};

use crate::stop::{Step, Stop};

/// How deep a tree may be before Python does the work.
const MAX_DEPTH: usize = 100;
/// How many nodes a tree may have, which keeps dictionaries that share children small.
const MAX_NODES: usize = 20_000;

#[derive(Debug, Clone, Copy)]
pub enum Compare {
    Eq,
    Ne,
    Lt,
    Gt,
    Lte,
    Gte,
}

/// One node, named after the types in `ast.py`.
pub enum Node<'py> {
    /// `subexpression`, `index_expression` and `pipe`.
    Chain(Vec<Node<'py>>),
    /// `identity` and `current`.
    Current,
    Field(Bound<'py, PyString>),
    Literal(Bound<'py, PyAny>),
    Index(isize),
    Slice(Bound<'py, PyAny>),
    Comparator(Compare, Box<[Node<'py>; 2]>),
    Or(Box<[Node<'py>; 2]>),
    And(Box<[Node<'py>; 2]>),
    Not(Box<[Node<'py>; 1]>),
    Expref(Box<[Node<'py>; 1]>),
    /// `key_val_pair`.
    Pair(Box<[Node<'py>; 1]>),
    Flatten(Box<[Node<'py>; 1]>),
    Projection(Box<[Node<'py>; 2]>),
    ValueProjection(Box<[Node<'py>; 2]>),
    Filter(Box<[Node<'py>; 3]>),
    Call(Bound<'py, PyString>, Vec<Node<'py>>),
    Dict(Vec<(Bound<'py, PyString>, Node<'py>)>),
    List(Vec<Node<'py>>),
}

struct Reader {
    depth: usize,
    nodes: usize,
}

/// Reads a parsed expression, or a part of one.
pub fn read<'py>(parsed: &Bound<'py, PyAny>) -> Step<Node<'py>> {
    Reader { depth: 0, nodes: 0 }.node(parsed)
}

fn dict<'a, 'py>(node: &'a Bound<'py, PyAny>) -> Step<&'a Bound<'py, PyDict>> {
    node.cast_exact::<PyDict>().map_err(|_| Stop::Decline)
}

fn item<'py>(node: &Bound<'py, PyAny>, key: &Bound<'py, PyString>) -> Step<Bound<'py, PyAny>> {
    dict(node)?.get_item(key)?.ok_or(Stop::Decline)
}

fn value<'py>(node: &Bound<'py, PyAny>) -> Step<Bound<'py, PyAny>> {
    item(node, intern!(node.py(), "value"))
}

fn text(value: Bound<'_, PyAny>) -> Step<Bound<'_, PyString>> {
    value
        .cast_into_exact::<PyString>()
        .map_err(|_| Stop::Decline)
}

fn compare(node: &Bound<'_, PyAny>) -> Step<Compare> {
    Ok(match text(value(node)?)?.to_cow()?.as_ref() {
        "eq" => Compare::Eq,
        "ne" => Compare::Ne,
        "lt" => Compare::Lt,
        "gt" => Compare::Gt,
        "lte" => Compare::Lte,
        "gte" => Compare::Gte,
        _ => return Err(Stop::Decline),
    })
}

fn index(value: &Bound<'_, PyAny>) -> Step<isize> {
    let number = value.cast_exact::<PyInt>().map_err(|_| Stop::Decline)?;
    Ok(number.extract()?)
}

impl Reader {
    fn node<'py>(&mut self, node: &Bound<'py, PyAny>) -> Step<Node<'py>> {
        self.depth += 1;
        self.nodes += 1;
        if self.depth > MAX_DEPTH || self.nodes > MAX_NODES {
            return Err(Stop::Decline);
        }
        let kind = text(item(node, intern!(node.py(), "type"))?)?;
        let read = match kind.to_cow()?.as_ref() {
            "identity" | "current" => Node::Current,
            "field" => Node::Field(text(value(node)?)?),
            "literal" => Node::Literal(value(node)?),
            "index" => Node::Index(index(&value(node)?)?),
            "slice" => self.slice(node)?,
            "subexpression" | "index_expression" | "pipe" => Node::Chain(self.children(node)?),
            "multi_select_list" => Node::List(self.children(node)?),
            "multi_select_dict" => Node::Dict(self.pairs(node)?),
            "function_expression" => Node::Call(text(value(node)?)?, self.children(node)?),
            "comparator" => Node::Comparator(compare(node)?, self.exactly(node)?),
            "or_expression" => Node::Or(self.exactly(node)?),
            "and_expression" => Node::And(self.exactly(node)?),
            "not_expression" => Node::Not(self.exactly(node)?),
            "expref" => Node::Expref(self.exactly(node)?),
            "key_val_pair" => Node::Pair(self.exactly(node)?),
            "flatten" => Node::Flatten(self.exactly(node)?),
            "projection" => Node::Projection(self.exactly(node)?),
            "value_projection" => Node::ValueProjection(self.exactly(node)?),
            "filter_projection" => Node::Filter(self.exactly(node)?),
            _ => return Err(Stop::Decline),
        };
        self.depth -= 1;
        Ok(read)
    }

    fn list<'py>(node: &Bound<'py, PyAny>) -> Step<Bound<'py, PyList>> {
        item(node, intern!(node.py(), "children"))?
            .cast_into_exact::<PyList>()
            .map_err(|_| Stop::Decline)
    }

    fn children<'py>(&mut self, node: &Bound<'py, PyAny>) -> Step<Vec<Node<'py>>> {
        Self::list(node)?
            .iter()
            .map(|child| self.node(&child))
            .collect()
    }

    fn exactly<'py, const N: usize>(
        &mut self,
        node: &Bound<'py, PyAny>,
    ) -> Step<Box<[Node<'py>; N]>> {
        let children = self.children(node)?.into_boxed_slice();
        children.try_into().map_err(|_| Stop::Decline)
    }

    fn pairs<'py>(
        &mut self,
        node: &Bound<'py, PyAny>,
    ) -> Step<Vec<(Bound<'py, PyString>, Node<'py>)>> {
        Self::list(node)?
            .iter()
            .map(|child| Ok((text(value(&child)?)?, self.node(&child)?)))
            .collect()
    }

    fn slice<'py>(&mut self, node: &Bound<'py, PyAny>) -> Step<Node<'py>> {
        let parts = Self::list(node)?;
        let plain = parts
            .iter()
            .all(|part| part.is_none() || part.is_exact_instance_of::<PyInt>());
        if parts.len() != 3 || !plain {
            return Err(Stop::Decline);
        }
        let arguments = (parts.get_item(0)?, parts.get_item(1)?, parts.get_item(2)?);
        Ok(Node::Slice(
            node.py().get_type::<PySlice>().call1(arguments)?,
        ))
    }
}
