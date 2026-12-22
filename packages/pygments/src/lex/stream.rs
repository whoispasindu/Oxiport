//! The iterator over the tokens of a text.

use pyo3::exceptions::{PyRuntimeError, PyStopIteration, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyString, PyTuple};
use pyo3::{PyTraverseError, PyVisit};

use super::child::table_of;
use super::context::{Context, Situation};
use super::engine::{Call, Engine, Frame, OwnKinds, Pause, Token};
use super::json::scan;
use super::nested::Nested;
use super::table::Table;
use crate::kind::Kinds;
use crate::position::Positions;

const FIRST_BATCH: usize = 64;
const LARGEST_BATCH: usize = 4096;

/// Gives the tokens of a text, like the generators of the original.
#[pyclass(weakref, module = "oxiport_pygments._core")]
pub struct Tokens {
    engine: Engine,
    batch: Vec<Token>,
    next: usize,
    most: usize,
    call: Option<Call>,
    /// The tokens of the function that runs now.
    items: Option<Py<PyIterator>>,
    offset: usize,
    error: Option<PyErr>,
    is_finished: bool,
    /// Whether to leave out the positions.
    is_pairs: bool,
    kinds: Kinds,
}

/// A token, before it becomes a Python object.
pub enum Piece<'py> {
    Own(Token),
    /// An item from a Python function, ready to be given out.
    Other(Bound<'py, PyAny>),
}

/// Lex a text, starting with a stack of states. Return None if only Python can do it.
///
/// With a context, the text and the stack come from there.
#[pyfunction]
#[pyo3(signature = (lexer, text, stack, context=None, is_pairs=false, is_yaml=false))]
pub fn tokens(
    lexer: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    stack: &Bound<'_, PyAny>,
    context: Option<&Bound<'_, PyAny>>,
    is_pairs: bool,
    is_yaml: bool,
) -> PyResult<Option<Tokens>> {
    if Nested::is_deep() {
        return Ok(None);
    }
    let py = lexer.py();
    let Some(table) = table_of(lexer)? else {
        return Ok(None);
    };
    let rules = table.get();
    let context = context.map(|context| Context::new(context, is_yaml));
    let (text, now) = match &context {
        Some(context) => (context.text(py)?, context.read(py, rules)?),
        None => (text.clone(), read_stack(stack, rules)),
    };
    let content = text.cast_exact::<PyString>().ok();
    let content = content.and_then(|text| text.extract::<String>().ok());
    let (Some(content), Some(now), Some(_)) = (content, now, rules.number("root")) else {
        return Ok(None);
    };
    let positions = Positions::new(&content);
    let at = positions.byte(&content, now.at);
    if positions.character(&content, at) != now.at {
        return Ok(None);
    }
    let frame = Frame {
        lexer: lexer.clone().unbind(),
        table: table.unbind(),
        stack: now.stack,
        below: now.below,
        start: 0,
        end: positions.byte(&content, now.end),
        at,
        depth: 0,
        text: Some(text.unbind()),
    };
    let engine = Engine::new(content, Some(frame), OwnKinds::load(py)?, context);
    Ok(Some(Tokens::new(engine, is_pairs)))
}

/// The start of a text, or None if there is no such state.
fn read_stack(stack: &Bound<'_, PyAny>, table: &Table) -> Option<Situation> {
    let names: Vec<String> = stack.extract().ok()?;
    let stack = table.numbers(&names).filter(|stack| !stack.is_empty())?;
    Some(Situation {
        at: 0,
        end: usize::MAX,
        stack,
        below: 0,
    })
}

/// Lex a JSON text. Return None if only Python can do it.
#[pyfunction]
pub fn json_tokens(text: &Bound<'_, PyAny>, is_pairs: bool) -> PyResult<Option<Tokens>> {
    let py = text.py();
    let text = text.cast_exact::<PyString>().ok();
    let Some(content) = text.and_then(|text| text.extract::<String>().ok()) else {
        return Ok(None);
    };
    let batch = scan(py, &content)?;
    let engine = Engine::new(content, None, OwnKinds::load(py)?, None);
    let mut tokens = Tokens::new(engine, is_pairs);
    tokens.batch = batch;
    Ok(Some(tokens))
}

impl Tokens {
    fn new(engine: Engine, is_pairs: bool) -> Self {
        Self {
            engine,
            batch: Vec::new(),
            next: 0,
            most: FIRST_BATCH,
            call: None,
            items: None,
            offset: 0,
            error: None,
            is_finished: false,
            is_pairs,
            kinds: Kinds::default(),
        }
    }

    pub fn is_pairs(&self) -> bool {
        self.is_pairs
    }

    pub fn text(&self, token: Token) -> &str {
        let range = token.start..token.end;
        self.engine.text.get(range).unwrap_or_default()
    }

    /// The next token, or None at the end.
    pub fn piece<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Piece<'py>>> {
        loop {
            if let Some(token) = self.batch.get(self.next) {
                self.next += 1;
                return Ok(Some(Piece::Own(*token)));
            }
            if let Some(call) = self.call.take() {
                let _nested = Nested::enter();
                let items = call.function.bind(py).call1(call.arguments.bind(py));
                let items = items.and_then(|items| items.try_iter());
                self.items = Some(items.map_err(|error| self.fail(error))?.unbind());
                self.offset = call.offset;
            }
            if let Some(items) = &self.items {
                let nested = Nested::enter();
                let item = items.bind(py).clone().next();
                drop(nested);
                match item {
                    Some(Ok(item)) => {
                        return self.other(&item).map(|item| Some(Piece::Other(item)));
                    }
                    Some(Err(error)) => return Err(self.fail(error)),
                    None => self.items = None,
                }
            }
            if let Some(error) = self.error.take() {
                return Err(self.fail(error));
            }
            if self.is_finished {
                return Ok(None);
            }
            self.fill(py);
        }
    }

    fn fail(&mut self, error: PyErr) -> PyErr {
        self.is_finished = true;
        self.items = None;
        Python::attach(|py| {
            if !error.is_instance_of::<PyStopIteration>(py) {
                return error;
            }
            let outer = PyRuntimeError::new_err("generator raised StopIteration");
            outer.set_cause(py, Some(error));
            outer
        })
    }

    fn fill(&mut self, py: Python<'_>) {
        self.batch.clear();
        self.next = 0;
        let (engine, batch, most) = (&mut self.engine, &mut self.batch, self.most);
        match py.detach(|| engine.run(batch, most)) {
            Ok(Pause::Full) => self.most = (most * 4).min(LARGEST_BATCH),
            Ok(Pause::Finished) => self.is_finished = true,
            Ok(Pause::Call(call)) => self.call = Some(call),
            Err(error) => self.error = Some(error),
        }
    }

    /// Prepare an item of a Python function.
    fn other<'py>(&self, item: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        if self.offset == 0 && !self.is_pairs {
            return Ok(item.clone());
        }
        let [at, kind, value] = three(item)?;
        let parts = if self.is_pairs {
            vec![kind, value]
        } else {
            vec![at.add(self.offset)?, kind, value]
        };
        Ok(PyTuple::new(item.py(), parts)?.into_any())
    }
}

/// The error for using an iterator while it is at work.
pub fn is_running() -> PyErr {
    PyValueError::new_err("generator already executing")
}

/// The position, the type and the text of an item.
fn three<'py>(item: &Bound<'py, PyAny>) -> PyResult<[Bound<'py, PyAny>; 3]> {
    let parts = item.try_iter()?.take(4).collect::<PyResult<Vec<_>>>()?;
    let count = parts.len();
    parts.try_into().map_err(|_| {
        PyValueError::new_err(if count > 3 {
            "too many values to unpack (expected 3)".to_owned()
        } else {
            format!("not enough values to unpack (expected 3, got {count})")
        })
    })
}

#[pymethods]
impl Tokens {
    fn __iter__(this: PyRef<'_, Self>) -> PyRef<'_, Self> {
        this
    }

    fn __next__<'py>(this: &Bound<'py, Self>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = this.py();
        let mut tokens = this.try_borrow_mut().map_err(|_| is_running())?;
        let token = match tokens.piece(py)? {
            None => return Ok(None),
            Some(Piece::Own(token)) => token,
            Some(Piece::Other(item)) => return Ok(Some(item)),
        };
        let value = PyString::new(py, tokens.text(token));
        let kind = tokens.kinds.object(py, token.kind).bind(py).clone();
        if tokens.is_pairs {
            return Ok(Some((kind, value).into_pyobject(py)?.into_any()));
        }
        let at = tokens.at(token);
        Ok(Some((at, kind, value).into_pyobject(py)?.into_any()))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(call) = &self.call {
            visit.call(&call.function)?;
            visit.call(&call.arguments)?;
        }
        visit.call(&self.items)?;
        self.engine.traverse(&visit)
    }

    /// Stop early, like the method of a generator.
    fn close(this: &Bound<'_, Self>) -> PyResult<()> {
        let mut tokens = this.try_borrow_mut().map_err(|_| is_running())?;
        tokens.is_finished = true;
        tokens.batch.clear();
        tokens.call = None;
        tokens.items = None;
        tokens.error = None;
        Ok(())
    }
}

impl Tokens {
    fn at(&self, token: Token) -> usize {
        self.engine
            .positions
            .character(&self.engine.text, token.start)
    }
}
