//! Run the generated grammar using a stack of states and a flat list of children.

mod state;
mod stream;
mod table;
pub(crate) use stream::advance;
pub(crate) use table::Compiled;

use crate::stop::{Found, Stop, Watch};
use crate::tokenize::{KINDS, Kind, Token};
use pyo3::prelude::*;
use pyo3::types::PyList;
use table::{State, Tables};

struct Frame {
    state: usize,
    base: usize,
}

struct Parser<'a, 'py> {
    py: Python<'py>,
    tables: &'a Tables,
    classes: &'a [Py<PyAny>],
    stack: Vec<Frame>,
    nodes: Vec<Bound<'py, PyAny>>,
    checked: Vec<bool>,
    source: Option<&'a Bound<'py, PyAny>>,
    recovery: bool,
    omitted: Vec<usize>,
    indent: usize,
    watch: Watch,
}

pub(crate) fn run<'py>(
    py: Python<'py>,
    compiled: &Compiled,
    grammar: &Bound<'py, PyAny>,
    classes: &[Py<PyAny>],
    tokens: Vec<Token>,
    source: Option<&Bound<'py, PyAny>>,
    recovery: bool,
) -> Found<Bound<'py, PyAny>> {
    let tables = compiled.0.as_ref().ok_or(Stop::NotMine)?;
    tables.check(grammar)?;
    let mut parser = Parser {
        py,
        tables,
        classes,
        stack: vec![Frame {
            state: tables.start,
            base: 0,
        }],
        nodes: Vec::new(),
        checked: vec![
            false;
            tables
                .states
                .len()
                .checked_mul(tables.labels.len())
                .ok_or(Stop::NotMine)?
        ],
        recovery,
        source,
        omitted: Vec::new(),
        indent: 0,
        watch: Watch::default(),
    };
    for token in tokens {
        parser.watch.step()?;
        if !parser.skip(token.kind) {
            parser.add(&token)?;
        }
    }

    parser.finish()
}

impl<'a, 'py> Parser<'a, 'py> {
    fn finish(&mut self) -> Found<Bound<'py, PyAny>> {
        let py = self.py;
        while self.state()?.final_ {
            self.watch.step()?;
            if !self
                .state()?
                .object
                .bind(py)
                .getattr(pyo3::intern!(py, "is_final"))?
                .is_truthy()?
            {
                return Err(Stop::NotMine);
            }
            if self.stack.len() == 1 {
                return self.node(self.state()?, 0);
            }
            self.pop()?;
        }
        Err(Stop::NotMine)
    }

    fn skip(&mut self, kind: Kind) -> bool {
        if self.recovery {
            if kind == Kind::Indent {
                self.indent = self.indent.saturating_add(1);
            }
            if kind == Kind::Dedent {
                let omit = self.omitted.last() == Some(&self.indent);
                self.indent = self.indent.saturating_sub(1);
                if omit {
                    self.omitted.pop();
                    return true;
                }
            }
        }
        false
    }

    fn top(&self) -> Found<&Frame> {
        self.stack.last().ok_or(Stop::NotMine)
    }

    fn state(&self) -> Found<&'a State> {
        self.tables.state(self.top()?.state)
    }

    fn change(&mut self, state: usize) -> Found<()> {
        self.stack.last_mut().ok_or(Stop::NotMine)?.state = state;
        Ok(())
    }

    fn class(&self, i: usize) -> Found<&Bound<'py, PyAny>> {
        self.classes
            .get(i)
            .map(|c| c.bind(self.py))
            .ok_or(Stop::NotMine)
    }

    fn add(&mut self, token: &Token) -> Found<()> {
        let label = self.tables.symbol(self.py, token.kind, &token.value)?;
        let mut recovering = false;
        loop {
            self.watch.step()?;
            let current = self.top()?.state;
            if let Some(plan) = self
                .tables
                .plan(self.py, current, label, &mut self.checked)?
            {
                self.shift(plan, token, label)?;
                break;
            }
            if self.state()?.final_ {
                self.pop()?;
            } else if !self.implicit_newline(token)? {
                if !self.recovery {
                    return Err(Stop::NotMine);
                }
                recovering = true;
                if !self.recover(token)? {
                    break;
                }
            }
        }
        if recovering
            && self.state()?.name == "suite"
            && let Some(stmt) = self.state()?.stmt
        {
            self.change(stmt)?;
        }
        Ok(())
    }

    fn shift(&mut self, plan: &table::Plan, token: &Token, label: usize) -> Found<()> {
        self.change(plan.next)?;
        for &state in &plan.pushes {
            self.watch.step()?;
            self.stack.push(Frame {
                state,
                base: self.nodes.len(),
            });
        }
        let keyword = token.kind == Kind::Name && label >= KINDS.len();
        let cls = self.class(if keyword {
            KINDS.len()
        } else {
            token.kind as usize
        })?;
        let leaf = if let Some(value) = self.source
            && token.value == crate::lines::text(value)?
        {
            cls.call1((value, token.pos, &token.prefix))?
        } else {
            cls.call1((&token.value, token.pos, &token.prefix))?
        };
        self.nodes.push(leaf);
        Ok(())
    }

    fn pop(&mut self) -> Found<()> {
        let frame = self.stack.pop().ok_or(Stop::NotMine)?;
        if self.nodes.len().saturating_sub(frame.base) != 1 {
            let node = self.node(self.tables.state(frame.state)?, frame.base)?;
            self.nodes.truncate(frame.base);
            self.nodes.push(node);
        }
        Ok(())
    }

    fn node(&self, state: &State, base: usize) -> Found<Bound<'py, PyAny>> {
        let children = self.nodes.get(base..).ok_or(Stop::NotMine)?;
        let list = PyList::new(self.py, children)?;
        if let Some(cls) = &state.class {
            return cls.bind(self.py).call1((list,)).map_err(|_| Stop::NotMine);
        }
        if state.name == "suite" {
            list.del_item(1)?;
            list.del_item(list.len().checked_sub(1).ok_or(Stop::NotMine)?)?;
        }
        Ok(self.class(DEFAULT)?.call1((&state.rule, list))?)
    }

    fn implicit_newline(&mut self, t: &Token) -> Found<bool> {
        if !matches!(t.kind, Kind::End | Kind::Dedent) || self.state()?.name != "simple_stmt" {
            return Ok(false);
        }
        if t.kind == Kind::Dedent {
            let last = self.nodes.last().ok_or(Stop::NotMine)?;
            let value = last
                .call_method0(pyo3::intern!(self.py, "get_last_leaf"))
                .map_err(|_| Stop::NotMine)?
                .getattr("value")?;
            if crate::lines::text(&value)?.ends_with(['\r', '\n']) {
                return Ok(false);
            }
        }
        let current = self.top()?.state;
        if let Some(plan) =
            self.tables
                .plan(self.py, current, Kind::Newline as usize, &mut self.checked)?
            && plan.pushes.is_empty()
            && self.tables.state(plan.next)?.final_
        {
            self.change(plan.next)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn recover(&mut self, token: &Token) -> Found<bool> {
        let mut base = self.nodes.len();
        loop {
            self.watch.step()?;
            let name = &self.state()?.name;
            if name == "file_input"
                || (name == "suite" && base.saturating_sub(self.top()?.base) != 1)
            {
                break;
            }
            base = self.stack.pop().ok_or(Stop::NotMine)?.base;
        }
        if base < self.nodes.len() {
            let list = PyList::new(self.py, self.nodes.drain(base..))?;
            let error = self.class(ERROR_NODE)?.call1((list,))?;
            self.nodes.push(error);
            return Ok(true);
        }
        if token.kind == Kind::Indent {
            self.omitted.push(self.indent);
        }
        let label = self
            .tables
            .labels
            .get(token.kind as usize)
            .ok_or(Stop::NotMine)?;
        let name = label
            .bind(self.py)
            .getattr(pyo3::intern!(self.py, "name"))?;
        let error =
            self.class(ERROR_LEAF)?
                .call1((name, &token.value, token.pos, &token.prefix))?;
        self.nodes.push(error);
        Ok(false)
    }
}

/// Indices after the token classes and Keyword in the list built by _fast.
const DEFAULT: usize = 14;
const ERROR_NODE: usize = 15;
const ERROR_LEAF: usize = 16;
