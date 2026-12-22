//! One state of a lexer.

use std::sync::OnceLock;

use pyo3::prelude::*;
use pyo3::types::{PyInt, PyList, PyString, PyTuple};

use super::action::{Action, Part, Types};
use super::rule::Rule;
use super::table::Table;
use crate::regex::Dispatch;

/// The rules of a state.
pub struct State {
    /// The list that the rules come from.
    pub source: Py<PyList>,
    pub rules: Vec<Ready>,
    dispatch: OnceLock<Dispatch>,
}

/// A rule that the engine can run.
pub struct Ready {
    pub rule: Py<Rule>,
    pub action: Action,
    /// The function of the action, for when only Python can run it.
    pub function: Py<PyAny>,
    pub moves: Vec<Move>,
    /// The moves as the original writes them.
    pub new_state: Py<PyAny>,
}

/// A change of the stack of states.
#[derive(Clone, Copy)]
pub enum Move {
    Pop(usize),
    PushSame,
    Push(usize),
}

impl State {
    /// Read the rules of a state, or return None if only Python can run them.
    pub fn read<'py>(
        rules: &Bound<'py, PyList>,
        table: &Table,
        types: &Types<'py>,
    ) -> PyResult<Option<Self>> {
        let source = rules.clone().unbind();
        let rules = rules
            .iter()
            .map(|rule| Ready::read(&rule, table, types))
            .collect::<PyResult<Option<_>>>()?;
        Ok(rules.map(|rules| Self {
            source,
            rules,
            dispatch: OnceLock::new(),
        }))
    }

    /// Whether no rule needs a function in Python.
    pub fn is_pure(&self) -> bool {
        let needs_python = |action: &Action| match action {
            Action::Call | Action::Indent(_) => true,
            Action::Groups(parts) => parts.iter().any(|part| matches!(part, Part::Indent(_))),
            Action::Nothing | Action::Token(_) | Action::Using(_) => false,
        };
        !self.rules.iter().any(|ready| needs_python(&ready.action))
    }

    /// The rules that can match before a byte, or before the end.
    pub fn candidates(&self, byte: Option<u8>) -> impl Iterator<Item = &Ready> {
        let dispatch = self.dispatch.get_or_init(|| {
            let first_bytes = self
                .rules
                .iter()
                .map(|ready| ready.rule.get().first_bytes());
            Dispatch::new(first_bytes.zip(0..).collect())
        });
        let mut from = Some(0);
        std::iter::from_fn(move || {
            let (rule, next) = dispatch.pick(byte, from?)?;
            from = next;
            self.rules.get(rule as usize)
        })
    }
}

impl Ready {
    fn read<'py>(
        rule: &Bound<'py, PyAny>,
        table: &Table,
        types: &Types<'py>,
    ) -> PyResult<Option<Self>> {
        let Ok(parts) = rule.cast_exact::<PyTuple>() else {
            return Ok(None);
        };
        let (rule, function, moves): (Bound<'py, PyAny>, Bound<'py, PyAny>, Bound<'py, PyAny>) =
            parts.extract()?;
        let Ok(rule) = rule.cast_into_exact::<Rule>() else {
            return Ok(None);
        };
        let new_state = moves.clone().unbind();
        let Some(moves) = Move::read(&moves, table)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            action: Action::read(&function, rule.get().groups(), types)?,
            function: function.unbind(),
            rule: rule.unbind(),
            moves,
            new_state,
        }))
    }
}

impl Move {
    fn read(moves: &Bound<'_, PyAny>, table: &Table) -> PyResult<Option<Vec<Self>>> {
        if moves.is_none() {
            return Ok(Some(Vec::new()));
        }
        if moves.is_exact_instance_of::<PyInt>() {
            let count: i64 = moves.extract()?;
            let count = usize::try_from(-count).ok().filter(|&count| count > 0);
            return Ok(count.map(|count| vec![Self::Pop(count)]));
        }
        if let Ok(names) = moves.cast::<PyTuple>() {
            return names.iter().map(|name| Self::one(&name, table)).collect();
        }
        Ok(moves.eq("#push")?.then(|| vec![Self::PushSame]))
    }

    fn one(name: &Bound<'_, PyAny>, table: &Table) -> PyResult<Option<Self>> {
        let Ok(name) = name.cast::<PyString>() else {
            return Ok(None);
        };
        Ok(match &*name.to_cow()? {
            "#pop" => Some(Self::Pop(1)),
            "#push" => Some(Self::PushSame),
            name => table.number(name).map(Self::Push),
        })
    }

    /// Change a stack like the original does. The first state always stays.
    pub fn apply(self, stack: &mut Vec<usize>) {
        match self {
            Self::Pop(count) => stack.truncate(stack.len().saturating_sub(count).max(1)),
            Self::PushSame => stack.extend(stack.last().copied()),
            Self::Push(state) => stack.push(state),
        }
    }
}
