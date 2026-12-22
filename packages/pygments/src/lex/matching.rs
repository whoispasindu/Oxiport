//! Runs one rule, in Rust or with Python's `re`, and starts Python functions.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyList, PyString};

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
        let text = self.part(py, frame);
        rule.compiled(py)?.call1((text, at, end))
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
            is_direct: frame.depth == 0,
        })
    }

    /// After a function has run, look for changed rules. Return a call that goes on with them.
    pub fn check_rules(&mut self, frame: &mut Frame) -> PyResult<Option<Call>> {
        static IS_CURRENT: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        static LOOP: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        frame.checked = self.calls;
        Python::attach(|py| {
            let table = frame.table.clone_ref(py);
            let rules = table.get().source.bind(py);
            let is_current = IS_CURRENT.import(py, "oxiport_pygments.lexer", "_is_current")?;
            if is_current.call1((rules, &table))?.is_truthy()? {
                return Ok(None);
            }
            if let Some(context) = self.context_of(frame) {
                return context
                    .hand_over(frame, &self.text, &self.positions)
                    .map(Some);
            }
            let start = self.positions.character(&self.text, frame.start);
            let at = self.positions.character(&self.text, frame.at) - start;
            let names: Vec<_> = frame
                .stack
                .iter()
                .map(|&state| table.get().name(state))
                .collect();
            let names = PyList::new(py, names)?;
            let last = frame.stack.last().filter(|_| !frame.has_moved);
            let last = last.and_then(|&state| table.get().state(state));
            let last = last.map(|state| state.source.clone_ref(py));
            let text = self.part(py, frame);
            let arguments = (rules, &frame.lexer, text, names, at, last).into_pyobject(py)?;
            let function = LOOP.import(py, "oxiport_pygments.lexer", "_python_tokens")?;
            Ok(Some(Call {
                function: function.clone().unbind(),
                arguments: arguments.unbind(),
                offset: start,
                is_direct: frame.depth == 0,
            }))
        })
    }

    /// The text of the frame as a Python string.
    fn part<'py>(&self, py: Python<'py>, frame: &mut Frame) -> Bound<'py, PyAny> {
        let part = self.text.get(frame.start..frame.end).unwrap_or_default();
        let text = frame
            .text
            .get_or_insert_with(|| PyString::new(py, part).into_any().unbind());
        text.bind(py).clone()
    }
}
