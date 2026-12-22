//! Runs the actions of rules that are more than one token.

use pyo3::prelude::*;

use super::action::{Action, Part, Using};
use super::engine::{Engine, Frame, Pause, Task, Token};
use super::state::Ready;
use super::yaml::{Indent, Matched};

/// How to go on after an action.
pub enum Next {
    Same(Frame),
    Other(Option<Pause>),
}

impl Engine {
    /// Run an action that is more than one token.
    pub fn act(
        &mut self,
        ready: &Ready,
        mut frame: Frame,
        tokens: &mut Vec<Token>,
    ) -> PyResult<Next> {
        match &ready.action {
            Action::Groups(parts) => self.groups(ready, parts, frame, tokens),
            Action::Using(using) => match self.child(&frame, using, 0)? {
                Some(child) => Ok(self.split(ready, frame, vec![child])),
                None => self.call(ready, frame),
            },
            Action::Indent(indent) if self.has_levels(&frame) => {
                let is_done = self.indent(indent, &mut frame, 0, tokens);
                self.change_state(ready, &mut frame, is_done);
                Ok(Next::Same(frame))
            }
            Action::Indent(_) | Action::Call | Action::Nothing | Action::Token(_) => {
                self.call(ready, frame)
            }
        }
    }

    fn groups(
        &mut self,
        ready: &Ready,
        parts: &[Part],
        mut frame: Frame,
        tokens: &mut Vec<Token>,
    ) -> PyResult<Next> {
        let has_indent = parts.iter().any(|part| matches!(part, Part::Indent(_)));
        if has_indent && !self.has_levels(&frame) {
            return self.call(ready, frame);
        }
        let is_plain = !parts.iter().any(|part| matches!(part, Part::Using(_)));
        if is_plain {
            for (part, group) in parts.iter().zip(1..) {
                match part {
                    Part::Token(kind) => self.push(&frame, group, *kind, tokens),
                    Part::Indent(indent) => {
                        self.indent(indent, &mut frame, group, tokens);
                    }
                    Part::Nothing | Part::Using(_) => {}
                }
            }
            self.go_on(ready, &mut frame);
            return Ok(Next::Same(frame));
        }
        let mut tasks = Vec::new();
        for (part, group) in parts.iter().zip(1..) {
            match (part, self.group(&frame, group)) {
                (Part::Token(kind), Some((start, end))) if start < end => {
                    let kind = *kind;
                    tasks.push(Task::Token(Token { start, end, kind }));
                }
                (Part::Using(using), Some(_)) => match self.child(&frame, using, group)? {
                    Some(child) => tasks.push(child),
                    None => return self.call(ready, frame),
                },
                _ => {}
            }
        }
        Ok(self.split(ready, frame, tasks))
    }

    /// Whether the indentation of YAML is tracked here and not in Python.
    fn has_levels(&self, frame: &Frame) -> bool {
        let context = self.context_of(frame);
        context.is_some_and(|context| context.levels.is_some())
    }

    /// Track the indentation of YAML. Return whether the rule is done with its text.
    fn indent(
        &mut self,
        indent: &Indent,
        frame: &mut Frame,
        group: usize,
        tokens: &mut Vec<Token>,
    ) -> bool {
        let digit = self.group(frame, 1).filter(|_| group == 0);
        let digit = digit.and_then(|(start, end)| self.text.get(start..end)?.parse().ok());
        let matched = self.group(frame, group);
        let levels = self
            .context
            .as_mut()
            .and_then(|context| context.levels.as_mut());
        let (Some((start, end)), Some(levels)) = (matched, levels) else {
            return true;
        };
        let is_done = levels.apply(indent, &Matched { start, end, digit }, tokens);
        if !is_done {
            frame.stack.truncate(frame.stack.len().saturating_sub(2));
        }
        is_done
    }

    /// Do some tasks before going on with the frame.
    fn split(&mut self, ready: &Ready, mut frame: Frame, tasks: Vec<Task>) -> Next {
        self.go_on(ready, &mut frame);
        self.tasks.push(Task::Lex(frame));
        self.tasks.extend(tasks.into_iter().rev());
        Next::Other(None)
    }

    fn child(&mut self, frame: &Frame, using: &Using, group: usize) -> PyResult<Option<Task>> {
        let Some((start, end)) = self.group(frame, group) else {
            return Ok(None);
        };
        let child = Python::attach(|py| self.children.frame(py, using, frame, start, end))?;
        Ok(child.map(Task::Lex))
    }

    /// Let Python run the function of a rule.
    fn call(&mut self, ready: &Ready, mut frame: Frame) -> PyResult<Next> {
        let (call, new_state) = Python::attach(|py| {
            let call = self.prepare_call(py, ready, &mut frame)?;
            PyResult::Ok((call, ready.new_state.clone_ref(py)))
        })?;
        self.calls += 1;
        if let Some(context) = self.context.as_mut().filter(|_| frame.depth == 0) {
            context.wait_for(ready, new_state);
        } else {
            self.go_on(ready, &mut frame);
        }
        self.tasks.push(Task::Lex(frame));
        Ok(Next::Other(Some(Pause::Call(call))))
    }
}
