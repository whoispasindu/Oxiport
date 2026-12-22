//! The main loop: finds the first rule that matches, again and again.

use pyo3::exceptions::PyRecursionError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyTuple;

use super::act::Next;
use super::action::Action;
use super::child::Children;
use super::context::Context;
use super::state::Ready;
use super::table::Table;
use crate::kind::Kind;
use crate::position::Positions;
use crate::regex::Memory;

/// After this many rules, tokens that are ready are given out before the search goes on.
const MOST_ROUNDS: usize = 100_000;

/// Only lexers that are deeper inside each other than this are compared with the recursion limit.
const ALWAYS_ALLOWED: usize = 16;

/// A token as a part of the whole text.
#[derive(Clone, Copy)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

/// A lexer at work on a part of the text.
pub struct Frame {
    pub lexer: Py<PyAny>,
    pub table: Py<Table>,
    pub stack: Vec<usize>,
    /// How many more states are below the stack, in the context object only.
    pub below: usize,
    pub start: usize,
    pub end: usize,
    pub at: usize,
    /// How many lexers this one is inside of.
    pub depth: usize,
    /// How many functions had run when the rules were compared with the table.
    pub checked: usize,
    /// Whether the last rule changed the state.
    pub has_moved: bool,
    /// The part as a Python string, once it is needed.
    pub text: Option<Py<PyAny>>,
}

/// Something that is left to do. The last one comes first.
pub enum Task {
    Token(Token),
    Lex(Frame),
}

/// Why the engine stopped.
pub enum Pause {
    /// There are enough tokens for now.
    Full,
    Finished,
    /// Python has to run a function first.
    Call(Call),
}

/// A function of a rule that only Python can run.
pub struct Call {
    pub function: Py<PyAny>,
    pub arguments: Py<PyTuple>,
    /// What to add to the positions of its tokens.
    pub offset: usize,
    /// Whether the original gives out its tokens as they are.
    pub is_direct: bool,
}

/// The kinds that the engine uses by itself.
#[derive(Clone, Copy)]
pub struct OwnKinds {
    pub error: Kind,
    pub text: Kind,
    pub whitespace: Kind,
}

impl OwnKinds {
    pub fn load(py: Python<'_>) -> PyResult<Self> {
        static KINDS: PyOnceLock<OwnKinds> = PyOnceLock::new();
        KINDS.get_or_try_init(py, || Self::find(py)).copied()
    }

    fn find(py: Python<'_>) -> PyResult<Self> {
        Ok(Self {
            error: Kind::named(py, "Error")?,
            text: Kind::named(py, "Text")?,
            whitespace: Kind::named(py, "Whitespace")?,
        })
    }
}

/// Lexes a text step by step.
pub struct Engine {
    pub text: String,
    pub memory: Memory,
    pub positions: Positions,
    /// The context of an `ExtendedRegexLexer`. Lexers inside of it have none.
    pub context: Option<Context>,
    /// The lexers for parts of the text, to use them again.
    pub children: Children,
    pub tasks: Vec<Task>,
    kinds: OwnKinds,
    /// How many functions have run in Python.
    pub calls: usize,
    /// How many rules have matched in this run.
    rounds: usize,
}

impl Engine {
    pub fn new(
        text: String,
        frame: Option<Frame>,
        kinds: OwnKinds,
        context: Option<Context>,
    ) -> Self {
        Self {
            positions: Positions::new(&text),
            text,
            memory: Memory::default(),
            context,
            children: Children::default(),
            tasks: frame.into_iter().map(Task::Lex).collect(),
            kinds,
            calls: 0,
            rounds: 0,
        }
    }

    /// Add tokens until there are `most`, or until Python has to do something.
    pub fn run(&mut self, tokens: &mut Vec<Token>, most: usize) -> PyResult<Pause> {
        self.rounds = 0;
        while let Some(task) = self.tasks.pop() {
            match task {
                Task::Token(token) => tokens.push(token),
                Task::Lex(mut frame) => {
                    if frame.depth > ALWAYS_ALLOWED {
                        Python::attach(|py| check_depth(py, frame.depth))?;
                    }
                    if let Some(context) = &mut self.context
                        && let Some(rest) =
                            context.update(&mut frame, &self.text, &self.positions)?
                    {
                        return Ok(Pause::Call(rest));
                    }
                    if frame.checked < self.calls
                        && let Some(rest) = self.check_rules(&mut frame)?
                    {
                        return Ok(Pause::Call(rest));
                    }
                    if let Some(pause) = self.lex(frame, tokens, most)? {
                        return Ok(pause);
                    }
                }
            }
        }
        Ok(Pause::Finished)
    }

    /// Work on a frame. Return None if it is finished or if another task comes first.
    fn lex(
        &mut self,
        mut frame: Frame,
        tokens: &mut Vec<Token>,
        most: usize,
    ) -> PyResult<Option<Pause>> {
        let table = Python::attach(|py| frame.table.clone_ref(py));
        while tokens.len() < most && (self.rounds < MOST_ROUNDS || tokens.is_empty()) {
            self.rounds += 1;
            let state = frame
                .stack
                .last()
                .and_then(|&state| table.get().state(state));
            let byte = self.byte(&frame);
            let mut found = None;
            for ready in state.into_iter().flat_map(|state| state.candidates(byte)) {
                if self.matches(ready, &mut frame)? {
                    found = Some(ready);
                    break;
                }
            }
            let Some(ready) = found else {
                if self.no_match(&mut frame, byte, tokens)? {
                    continue;
                }
                return self.finish(&frame).map(|()| None);
            };
            if frame.below > 0
                && let Some(context) = &self.context
                && !Python::attach(|py| context.raise(py, &mut frame, &ready.moves))?
            {
                let rest = context.hand_over(&frame, &self.text, &self.positions)?;
                return Ok(Some(Pause::Call(rest)));
            }
            if let Action::Token(kind) = ready.action {
                self.push(&frame, 0, kind, tokens);
            } else if !matches!(ready.action, Action::Nothing) {
                match self.act(ready, frame, tokens)? {
                    Next::Same(same) => frame = same,
                    Next::Other(pause) => return Ok(pause),
                }
                continue;
            }
            self.go_on(ready, &mut frame);
        }
        self.tasks.push(Task::Lex(frame));
        Ok(Some(Pause::Full))
    }

    /// Leave the context the way the original does.
    fn finish(&self, frame: &Frame) -> PyResult<()> {
        let Some(context) = self.context_of(frame) else {
            return Ok(());
        };
        Python::attach(|py| {
            context.write(py, frame, &self.text, &self.positions)?;
            Ok(())
        })
    }

    pub fn context_of(&self, frame: &Frame) -> Option<&Context> {
        self.context.as_ref().filter(|_| frame.depth == 0)
    }

    fn byte(&self, frame: &Frame) -> Option<u8> {
        let bytes = self.text.as_bytes();
        (frame.at < frame.end).then(|| bytes.get(frame.at).copied())?
    }

    /// Do what the original does if no rule matches. Return false at the end of the text.
    fn no_match(
        &self,
        frame: &mut Frame,
        byte: Option<u8>,
        tokens: &mut Vec<Token>,
    ) -> PyResult<bool> {
        let Some(byte) = byte else {
            return Ok(false);
        };
        let start = frame.at;
        frame.at += match byte {
            0..0x80 => 1,
            0x80..0xe0 => 2,
            0xe0..0xf0 => 3,
            0xf0.. => 4,
        };
        let kind = if byte == b'\n' {
            if let Some(context) = self.context.as_ref().filter(|_| frame.depth == 0) {
                Python::attach(|py| {
                    context.write(py, frame, &self.text, &self.positions)?;
                    context.reset(py)
                })?;
                frame.below = 0;
            }
            frame.stack.clear();
            frame.stack.extend(frame.table.get().number("root"));
            if self.context_of(frame).is_some() {
                self.kinds.text
            } else {
                self.kinds.whitespace
            }
        } else {
            self.kinds.error
        };
        tokens.push(Token {
            start,
            end: frame.at,
            kind,
        });
        Ok(true)
    }

    /// The part of the text that a group matched.
    pub fn group(&self, frame: &Frame, number: usize) -> Option<(usize, usize)> {
        let (start, end) = self.memory.group(number)?;
        Some((frame.start + start, frame.start + end))
    }

    pub fn push(&self, frame: &Frame, group: usize, kind: Kind, tokens: &mut Vec<Token>) {
        if let Some((start, end)) = self.group(frame, group)
            && (group == 0 || start < end)
        {
            tokens.push(Token { start, end, kind });
        }
    }

    /// Move to the end of the match and change the state.
    pub fn go_on(&self, ready: &Ready, frame: &mut Frame) {
        let stays = self.context_of(frame).is_some() && matches!(ready.action, Action::Nothing);
        self.change_state(ready, frame, !stays);
    }

    pub fn change_state(&self, ready: &Ready, frame: &mut Frame, is_done: bool) {
        if let Some((_, end)) = self.group(frame, 0).filter(|_| is_done) {
            frame.at = end;
        }
        frame.has_moved = !ready.moves.is_empty();
        for step in &ready.moves {
            step.apply(&mut frame.stack);
        }
    }
}

/// Refuse lexers that are inside each other too often. In the original, each one takes two calls.
fn check_depth(py: Python<'_>, depth: usize) -> PyResult<()> {
    let limit = py.import("sys")?.call_method0("getrecursionlimit")?;
    if depth > limit.extract::<usize>()? / 2 {
        let message = "maximum recursion depth exceeded";
        return Err(PyRecursionError::new_err(message));
    }
    Ok(())
}
