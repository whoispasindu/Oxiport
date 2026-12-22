//! Keeps the `LexerContext` of an `ExtendedRegexLexer` in step with the engine.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyList, PySlice};

use super::engine::{Call, Frame};
use super::state::{Move, Ready};
use super::table::Table;
use super::yaml::Levels;
use crate::position::Positions;

/// How many states to take from the context object at a time.
const STATES_PER_LOAD: usize = 16;

/// A context object, and what to do once a function of a rule is done with it.
pub struct Context {
    pub object: Py<PyAny>,
    waiting: Option<Waiting>,
    /// The levels of the YAML lexer, if they are not in the object.
    pub levels: Option<Levels>,
}

/// How a rule goes on after its function.
struct Waiting {
    moves: Vec<Move>,
    new_state: Py<PyAny>,
}

/// What a context says about the position and the states.
pub struct Situation {
    pub at: usize,
    pub end: usize,
    pub stack: Vec<usize>,
    /// How many states are below the stack.
    pub below: usize,
}

impl Context {
    pub fn new(object: Bound<'_, PyAny>, levels: Option<Levels>) -> Self {
        Self {
            object: object.unbind(),
            waiting: None,
            levels,
        }
    }

    /// Whether no Python code can see the object, so that it does not have to be up to date all the time.
    #[expect(deprecated, reason = "the other way to count needs unsafe code")]
    pub fn is_hidden(&self, py: Python<'_>) -> PyResult<bool> {
        let object = self.object.bind(py);
        Ok(object.get_refcnt() == 1 && object.getattr("stack")?.get_refcnt() == 2)
    }

    pub fn text<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.object.bind(py).getattr("text")
    }

    /// Read the object, or return None if only Python can go on with it.
    pub fn read(&self, py: Python<'_>, table: &Table) -> PyResult<Option<Situation>> {
        let object = self.object.bind(py);
        let Ok(stack) = object.getattr("stack")?.cast_into_exact::<PyList>() else {
            return Ok(None);
        };
        let numbers = |number: Bound<'_, PyAny>| number.extract::<usize>().ok();
        let Some(below) = stack.len().checked_sub(1) else {
            return Ok(None);
        };
        let last = stack.get_item(below)?.extract::<String>().ok();
        let parts = (
            numbers(object.getattr("pos")?),
            numbers(object.getattr("end")?),
            last.and_then(|name| table.number(&name)),
        );
        let (Some(at), Some(end), Some(last)) = parts else {
            return Ok(None);
        };
        Ok(Some(Situation {
            at,
            end,
            stack: vec![last],
            below,
        }))
    }

    /// Take states from the object until some moves can be done. Return false if only Python can go on.
    pub fn raise(&self, py: Python<'_>, frame: &mut Frame, moves: &[Move]) -> PyResult<bool> {
        let missing = Move::depth(moves).saturating_sub(frame.stack.len());
        if frame.below == 0 || missing == 0 {
            return Ok(true);
        }
        let stack = self.object.bind(py).getattr("stack")?;
        let start = frame.below.saturating_sub(missing.max(STATES_PER_LOAD));
        let names = stack.cast_into_exact::<PyList>().ok();
        let names = names.map(|stack| stack.get_slice(start, frame.below));
        let names = names.and_then(|names| names.extract::<Vec<String>>().ok());
        let names = names.filter(|names| names.len() == frame.below - start);
        let Some(states) = names.and_then(|names| frame.table.get().numbers(&names)) else {
            return Ok(false);
        };
        frame.stack.splice(0..0, states);
        frame.below = start;
        Ok(true)
    }

    /// Give the object the position and the stack of the frame.
    pub fn write<'py>(
        &self,
        py: Python<'py>,
        frame: &Frame,
        text: &str,
        positions: &Positions,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.object.bind(py);
        object.setattr("pos", positions.character(text, frame.at))?;
        let names = frame
            .stack
            .iter()
            .map(|&state| frame.table.get().name(state));
        let names = PyList::new(py, names.collect::<Vec<_>>())?;
        let below = frame.below.cast_signed();
        object
            .getattr("stack")?
            .set_item(PySlice::new(py, below, isize::MAX, 1), names)?;
        Ok(object.clone())
    }

    /// Give the object a new stack, like the original does at the end of a line.
    pub fn reset(&self, py: Python<'_>) -> PyResult<()> {
        self.object.bind(py).setattr("stack", ["root"])
    }

    /// Note that a function of a rule is running.
    pub fn wait_for(&mut self, ready: &Ready, new_state: Py<PyAny>) {
        self.waiting = Some(Waiting {
            moves: ready.moves.clone(),
            new_state,
        });
    }

    /// Take over what a function has changed. Return a call that does the rest if only Python can.
    pub fn update(
        &mut self,
        frame: &mut Frame,
        text: &str,
        positions: &Positions,
    ) -> PyResult<Option<Call>> {
        let Some(waiting) = self.waiting.take() else {
            return Ok(None);
        };
        Python::attach(|py| {
            let table = frame.table.clone_ref(py);
            let table = table.get();
            if self.is_hidden(py)?
                && let Some(now) = self.read(py, table)?
            {
                frame.end = positions.byte(text, now.end);
                frame.at = positions.byte(text, now.at);
                frame.stack = now.stack;
                frame.below = now.below;
                let is_inside = positions.character(text, frame.at) == now.at;
                if is_inside && self.raise(py, frame, &waiting.moves)? {
                    for step in waiting.moves {
                        step.apply(&mut frame.stack);
                    }
                    return Ok(None);
                }
            }
            self.call_for_rest(py, frame, Some(waiting.new_state))
                .map(Some)
        })
    }

    /// Let Python go on from the state of the frame.
    pub fn hand_over(&self, frame: &Frame, text: &str, positions: &Positions) -> PyResult<Call> {
        Python::attach(|py| {
            self.write(py, frame, text, positions)?;
            self.call_for_rest(py, frame, None)
        })
    }

    fn call_for_rest(
        &self,
        py: Python<'_>,
        frame: &Frame,
        new_state: Option<Py<PyAny>>,
    ) -> PyResult<Call> {
        static LOOP: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let function = LOOP.import(py, "oxiport_pygments.lexer", "_python_context_tokens")?;
        let rules = frame.table.get().source.bind(py);
        let text = frame.text.as_ref();
        let object = self.object.bind(py);
        let arguments = (rules, &frame.lexer, text, object, new_state).into_pyobject(py)?;
        Ok(Call {
            function: function.clone().unbind(),
            arguments: arguments.unbind(),
            offset: 0,
            is_direct: true,
        })
    }
}

impl Move {
    /// How many states have to be on a stack for some moves.
    fn depth(moves: &[Self]) -> usize {
        let popped = moves.iter().map(|step| match step {
            Self::Pop(count) => *count,
            Self::PushSame | Self::Push(_) => 0,
        });
        popped.fold(1, usize::saturating_add)
    }
}
