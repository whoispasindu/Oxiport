//! Runs one rule, in Rust or with Python's `re`, and starts Python functions.

use pyo3::prelude::*;
use pyo3::types::PyString;

use super::engine::{Call, Engine, Frame};
use super::rule::Rule;
use super::state::Ready;
use crate::regex::NoAnswer;

impl Engine {
    /// Whether a rule matches at the position of the frame. The groups are in the memory then.
    pub fn matches(&mut self, ready: &Ready, frame: &mut Frame) -> PyResult<bool> {
        let rule = ready.rule.get();
        let program = rule.program().filter(|_| frame.at <= frame.end);
        if let Some(program) = program {
            let text = self.text.get(frame.start..frame.end).unwrap_or_default();
            match program.matches(text, frame.at - frame.start, &mut self.memory) {
                Ok(found) => return Ok(found),
                Err(NoAnswer::Interrupted(error)) => return Err(error),
                Err(NoAnswer::AskPython) => {}
            }
        }
        Python::attach(|py| self.matches_in_python(py, rule, frame))
    }

    fn matches_in_python(
        &mut self,
        py: Python<'_>,
        rule: &Rule,
        frame: &mut Frame,
    ) -> PyResult<bool> {
        let found = self.python_match(py, rule, frame)?;
        if found.is_none() {
            return Ok(false);
        }
        let start = self.positions.character(&self.text, frame.start);
        let spans: Vec<(isize, isize)> = found.getattr("regs")?.extract()?;
        let slots = spans.into_iter().flat_map(|(start, end)| [start, end]);
        let slots = slots.map(|at| {
            let at = usize::try_from(at).ok()?;
            Some(self.positions.byte(&self.text, start + at) - frame.start)
        });
        self.memory.set_slots(slots);
        Ok(true)
    }

    /// The match object of a rule at the position of the frame, or `None`.
    fn python_match<'py>(
        &mut self,
        py: Python<'py>,
        rule: &Rule,
        frame: &mut Frame,
    ) -> PyResult<Bound<'py, PyAny>> {
        let start = self.positions.character(&self.text, frame.start);
        let at = self.positions.character(&self.text, frame.at) - start;
        let end = self.positions.character(&self.text, frame.end) - start;
        let part = self.text.get(frame.start..frame.end).unwrap_or_default();
        let text = frame
            .text
            .get_or_insert_with(|| PyString::new(py, part).into_any().unbind());
        rule.compiled(py)?.call1((text.bind(py), at, end))
    }

    /// Prepare to call the function of a rule that has just matched.
    pub fn prepare_call(
        &mut self,
        py: Python<'_>,
        ready: &Ready,
        frame: &mut Frame,
    ) -> PyResult<Call> {
        let found = self.python_match(py, ready.rule.get(), frame)?;
        let lexer = frame.lexer.bind(py);
        let arguments = if let Some(context) = self.context_of(frame) {
            let object = context.write(py, frame, &self.text, &self.positions)?;
            (lexer, found, object).into_pyobject(py)?
        } else {
            (lexer, found).into_pyobject(py)?
        };
        Ok(Call {
            function: ready.function.clone_ref(py),
            arguments: arguments.unbind(),
            offset: self.positions.character(&self.text, frame.start),
        })
    }
}
