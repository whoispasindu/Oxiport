//! The iterator over the tokens of a text.

use pyo3::exceptions::{PyAttributeError, PyRuntimeError, PyStopIteration, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyList, PyString, PyTuple};
use pyo3::{PyTraverseError, PyVisit};

use super::child::table_of;
use super::context::{Context, Situation};
use super::engine::{Call, Engine, Frame, OwnKinds, Pause, Token};
use super::json::scan;
use super::nested::Nested;
use super::table::Table;
use super::yaml::Levels;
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
    /// Whether these tokens are given out as they are.
    is_direct: bool,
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
#[pyfunction]
#[pyo3(signature = (lexer, text, stack, is_pairs=false))]
pub fn tokens(
    lexer: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    stack: &Bound<'_, PyAny>,
    is_pairs: bool,
) -> PyResult<Option<Tokens>> {
    let Some(table) = find_table(lexer)? else {
        return Ok(None);
    };
    let Some(now) = read_stack(stack, table.get()) else {
        return Ok(None);
    };
    start(lexer, table, text, now, None, is_pairs)
}

/// Lex the text of a context, which is taken out of a list. Return None if only Python can do it.
#[pyfunction]
#[pyo3(signature = (lexer, held, is_pairs=false))]
pub fn context_tokens(
    lexer: &Bound<'_, PyAny>,
    held: &Bound<'_, PyList>,
    is_pairs: bool,
) -> PyResult<Option<Tokens>> {
    let py = lexer.py();
    let Some(table) = find_table(lexer)? else {
        return Ok(None);
    };
    let object = held.get_item(0)?;
    held.del_item(0)?;
    let mut context = Context::new(object, None);
    if context.is_hidden(py)?
        && let Some(now) = context.read(py, table.get())?
    {
        if now.below == 0 && !table.get().has_calls {
            context.levels = Levels::of(context.object.bind(py))?;
        }
        let text = context.text(py)?;
        let object = context.object.clone_ref(py);
        let tokens = start(lexer, table, &text, now, Some(context), is_pairs)?;
        if tokens.is_none() {
            held.append(object)?;
        }
        return Ok(tokens);
    }
    held.append(context.object)?;
    Ok(None)
}

/// The rules of a lexer, or None if only Python can run them now.
fn find_table<'py>(lexer: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, Table>>> {
    if Nested::is_deep() {
        return Ok(None);
    }
    let table = table_of(lexer)?;
    Ok(table.filter(|table| table.get().number("root").is_some()))
}

fn start(
    lexer: &Bound<'_, PyAny>,
    table: Bound<'_, Table>,
    text: &Bound<'_, PyAny>,
    now: Situation,
    context: Option<Context>,
    is_pairs: bool,
) -> PyResult<Option<Tokens>> {
    let content = text.cast_exact::<PyString>().ok();
    let Some(content) = content.and_then(|text| text.extract::<String>().ok()) else {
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
        checked: 0,
        has_moved: false,
        text: Some(text.clone().unbind()),
    };
    let engine = Engine::new(content, Some(frame), OwnKinds::load(lexer.py())?, context);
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
            is_direct: true,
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

    /// Whether there is a token that needs no more work.
    pub fn is_ready(&self) -> bool {
        self.next < self.batch.len()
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
                self.is_direct = call.is_direct;
            }
            if let Some(items) = &self.items {
                let nested = Nested::enter();
                let item = items.bind(py).clone().next();
                drop(nested);
                if let Some(item) = self.receive(item)? {
                    return Ok(Some(Piece::Other(item)));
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

    /// Take what came out of a Python function. Return None at its end.
    fn receive<'py>(
        &mut self,
        item: Option<PyResult<Bound<'py, PyAny>>>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        match item {
            Some(Ok(item)) => self.other(&item).map(Some),
            Some(Err(error)) => Err(self.fail(error)),
            None => {
                self.items = None;
                Ok(None)
            }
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
        if self.is_direct && !self.is_pairs {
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

    /// Pass a value to the function that gave the last token, like `yield from` does.
    fn send<'py>(
        this: &Bound<'py, Self>,
        value: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Self::pass(this, "send", (value,).into_pyobject(this.py())?)
    }

    /// Only there if the last token came from a function that takes errors.
    #[getter]
    fn throw<'py>(this: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        let tokens = this.try_borrow().map_err(|_| is_running())?;
        match tokens.receiver(this.py()) {
            Some(items) if items.hasattr("throw")? => this.getattr("_throw"),
            _ => Err(PyAttributeError::new_err("throw")),
        }
    }

    #[pyo3(name = "_throw", signature = (*error))]
    fn throw_into<'py>(
        this: &Bound<'py, Self>,
        error: Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Self::pass(this, "throw", error)
    }

    /// Stop early, like the method of a generator.
    fn close(this: &Bound<'_, Self>) -> PyResult<()> {
        let mut tokens = this.try_borrow_mut().map_err(|_| is_running())?;
        let items = tokens.receiver(this.py());
        tokens.is_finished = true;
        tokens.batch.clear();
        tokens.call = None;
        tokens.items = None;
        tokens.error = None;
        let close = items.map(|items| items.getattr_opt("close")).transpose()?;
        close.flatten().map_or(Ok(()), |close| {
            let _nested = Nested::enter();
            close.call0().map(drop)
        })
    }
}

impl Tokens {
    /// The iterator of the function that gave the last token, if the original would pass things on to it.
    fn receiver<'py>(&self, py: Python<'py>) -> Option<Bound<'py, PyAny>> {
        let items = self.items.as_ref();
        let items = items.filter(|_| self.is_direct && !self.is_pairs);
        items.map(|items| items.bind(py).clone().into_any())
    }

    /// Call a method of the function that gave the last token, then go on.
    fn pass<'py>(
        this: &Bound<'py, Self>,
        method: &str,
        arguments: Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = this.py();
        let mut tokens = this.try_borrow_mut().map_err(|_| is_running())?;
        if let Some(items) = tokens.receiver(py) {
            let nested = Nested::enter();
            let item = match items.call_method1(method, arguments) {
                Err(error) if error.is_instance_of::<PyStopIteration>(py) => None,
                item => Some(item),
            };
            drop(nested);
            if let Some(item) = tokens.receive(item)? {
                return Ok(item);
            }
        }
        drop(tokens);
        Self::__next__(this)?.ok_or_else(|| PyStopIteration::new_err(()))
    }

    fn at(&self, token: Token) -> usize {
        self.engine
            .positions
            .character(&self.engine.text, token.start)
    }
}
