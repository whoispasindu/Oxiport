//! Build the original slots and frozen dataclasses after a successful parse.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};

use crate::names::Names;
use crate::stop::{Found, Stop::NotMine, Watch};
use crate::token::Token;
use crate::tree::{Field, Kind, Node};

struct Builder<'a, 'py> {
    names: &'a Names,
    source: Bound<'py, PyAny>,
    tokens: &'a [Token],
    chain: Vec<Bound<'py, PyAny>>,
    nodes: Vec<Bound<'py, PyAny>>,
    watch: Watch,
}

pub fn make<'py>(
    names: &Names,
    input: &Bound<'py, PyAny>,
    tokens: &[Token],
    nodes: &[Node],
    no_location: bool,
) -> Found<Bound<'py, PyAny>> {
    let py = input.py();
    let source = if input.get_type().is(&names.source) {
        input.clone()
    } else {
        names.source.bind(py).call1((input,))?
    };
    let mut builder = Builder {
        names,
        source,
        tokens,
        chain: Vec::new(),
        nodes: Vec::with_capacity(nodes.len()),
        watch: Watch::default(),
    };
    if !no_location {
        builder.link()?;
    }
    for node in nodes {
        builder.watch.step()?;
        let obj = builder.node(node)?;
        builder.nodes.push(obj);
    }
    builder.nodes.pop().ok_or(NotMine)
}

impl<'py> Builder<'_, 'py> {
    fn link(&mut self) -> Found<()> {
        let py = self.source.py();
        self.chain.reserve(self.tokens.len());
        let mut previous = None;
        for token in self.tokens {
            self.watch.step()?;
            let obj = self.names.allocate.bind(py).call1((&self.names.token,))?;
            let kind = self.names.tokens.get(token.kind).ok_or(NotMine)?;
            obj.setattr(pyo3::intern!(py, "kind"), kind)?;
            self.positions(&obj, token, previous)?;
            previous = Some(token);
            obj.setattr(pyo3::intern!(py, "column"), token.column)?;
            obj.setattr(pyo3::intern!(py, "value"), self.value(token)?)?;
            obj.setattr(pyo3::intern!(py, "prev"), self.chain.last())?;
            if let Some(prev) = self.chain.last() {
                prev.setattr(pyo3::intern!(py, "next"), &obj)?;
            }
            self.chain.push(obj);
        }
        if let Some(last) = self.chain.last() {
            last.setattr(pyo3::intern!(py, "next"), py.None())?;
        }
        Ok(())
    }

    fn positions(
        &self,
        obj: &Bound<'py, PyAny>,
        token: &Token,
        previous: Option<&Token>,
    ) -> Found<()> {
        let py = obj.py();
        let start = pyo3::intern!(py, "start");
        let end = pyo3::intern!(py, "end");
        let line = pyo3::intern!(py, "line");
        let prev = self.chain.last().zip(previous);
        obj.setattr(end, token.end)?;
        if token.kind == "<EOF>" {
            obj.setattr(start, obj.getattr(end)?)?;
        } else if let Some((last, _)) = prev.filter(|(_, t)| t.end == token.start) {
            obj.setattr(start, last.getattr(end)?)?;
        } else {
            obj.setattr(start, token.start)?;
        }
        if let Some((last, _)) = prev.filter(|(_, t)| t.line == token.line) {
            obj.setattr(line, last.getattr(line)?)?;
        } else {
            obj.setattr(line, token.line)?;
        }
        Ok(())
    }

    fn value(&self, token: &Token) -> Found<Option<Bound<'py, PyAny>>> {
        let Some(value) = token.value.as_deref() else {
            return Ok(None);
        };
        let py = self.source.py();
        if token.start == 0
            && matches!(token.kind, "Name" | "Int" | "Float")
            && self.tokens.last().is_some_and(|eof| eof.end == token.end)
        {
            return Ok(Some(self.source.getattr(pyo3::intern!(py, "body"))?));
        }
        Ok(Some(PyString::new(py, value).into_any()))
    }

    fn location(&self, node: &Node) -> Found<Bound<'py, PyAny>> {
        let py = self.source.py();
        if self.chain.is_empty() {
            return Ok(py.None().into_bound(py));
        }
        let first = self.chain.get(node.start).ok_or(NotMine)?;
        let last = self.chain.get(node.end).ok_or(NotMine)?;
        let loc = self
            .names
            .allocate
            .bind(py)
            .call1((&self.names.location,))?;
        let start = pyo3::intern!(py, "start");
        let end = pyo3::intern!(py, "end");
        loc.setattr(start, first.getattr(start)?)?;
        loc.setattr(end, last.getattr(end)?)?;
        loc.setattr(pyo3::intern!(py, "start_token"), first)?;
        loc.setattr(pyo3::intern!(py, "end_token"), last)?;
        loc.setattr(pyo3::intern!(py, "source"), &self.source)?;
        Ok(loc)
    }

    fn node(&mut self, node: &Node) -> Found<Bound<'py, PyAny>> {
        let py = self.source.py();
        let class = self.names.class(node.kind)?;
        let obj = self.names.allocate.bind(py).call1((&class.cls,))?;
        let dict = obj.getattr(pyo3::intern!(py, "__dict__"))?;
        let dict = dict.cast_exact::<PyDict>().map_err(|_| NotMine)?;
        dict.set_item(pyo3::intern!(py, "loc"), self.location(node)?)?;
        for (key, field) in class.fields.iter().zip(&node.fields) {
            self.field(dict, key.bind(py), field)?;
        }
        if node.kind == Kind::Document {
            self.names.set.bind(py).call1((
                &obj,
                pyo3::intern!(py, "token_count"),
                self.tokens.len().saturating_sub(2),
            ))?;
        }
        Ok(obj)
    }

    fn field(
        &mut self,
        dict: &Bound<'py, PyDict>,
        key: &Bound<'py, PyString>,
        field: &Field,
    ) -> Found<()> {
        let py = dict.py();
        match field {
            Field::Absent => dict.set_item(key, py.None())?,
            Field::Flag(value) => dict.set_item(key, *value)?,
            Field::Operation(op) => {
                dict.set_item(key, self.names.operations.get(*op).ok_or(NotMine)?)?
            }
            Field::One(i) => dict.set_item(key, self.nodes.get(*i).ok_or(NotMine)?)?,
            Field::Many(indices) => {
                let mut items = Vec::with_capacity(indices.len());
                for index in indices {
                    self.watch.step()?;
                    items.push(self.nodes.get(*index).ok_or(NotMine)?);
                }
                dict.set_item(key, PyTuple::new(py, items)?)?;
            }
            Field::Text(i) => {
                if let Some(token) = self.chain.get(*i) {
                    dict.set_item(key, token.getattr(pyo3::intern!(py, "value"))?)?;
                } else {
                    let token = self.tokens.get(*i).ok_or(NotMine)?;
                    dict.set_item(key, self.value(token)?.ok_or(NotMine)?)?;
                }
            }
        }
        Ok(())
    }
}
