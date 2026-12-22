//! Where the tokens for a formatter come from.

use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyString, PyTuple};

use super::styles::Type;
use crate::lex::{Piece, Tokens, is_running};

/// An iterable of tokens. Tokens of our own lexers never become Python objects.
pub enum Source {
    Own(Py<Tokens>),
    Other(Py<PyIterator>),
}

/// What came out of a source.
pub enum Next<'py> {
    Done,
    Token,
    /// Something unusual that only Python can format.
    Odd(Bound<'py, PyAny>),
}

impl Source {
    pub fn new(tokens: &Bound<'_, PyAny>) -> PyResult<Self> {
        if let Ok(own) = tokens.cast_exact::<Tokens>()
            && own.try_borrow().is_ok_and(|own| own.is_pairs())
        {
            return Ok(Self::Own(own.clone().unbind()));
        }
        Ok(Self::Other(tokens.try_iter()?.unbind()))
    }

    /// Whether the next token is there without running any Python code.
    pub fn is_ready(&self, py: Python<'_>) -> bool {
        match self {
            Self::Own(tokens) => tokens.bind(py).try_borrow().is_ok_and(|own| own.is_ready()),
            Self::Other(_) => false,
        }
    }

    /// Call `write` with the type and the text of the next token.
    pub fn next<'py>(
        &self,
        py: Python<'py>,
        write: impl FnOnce(&Type<'_, 'py>, &str) -> PyResult<()>,
    ) -> PyResult<Next<'py>> {
        let item = match self {
            Self::Own(tokens) => {
                let mut tokens = tokens.bind(py).try_borrow_mut().map_err(|_| is_running())?;
                match tokens.piece(py)? {
                    None => return Ok(Next::Done),
                    Some(Piece::Own(token)) => {
                        write(&Type::Kind(token.kind), tokens.text(token))?;
                        return Ok(Next::Token);
                    }
                    Some(Piece::Other(item)) => item,
                }
            }
            Self::Other(tokens) => match tokens.bind(py).clone().next() {
                None => return Ok(Next::Done),
                Some(item) => item?,
            },
        };
        if let Some((kind, value)) = parts(&item)
            && let Ok(text) = value.to_cow()
        {
            write(&Type::Object(&kind), &text)?;
            return Ok(Next::Token);
        }
        Ok(Next::Odd(item))
    }

    /// An iterator over an odd item and everything after it.
    pub fn rest<'py>(&self, odd: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = odd.py();
        let rest = match self {
            Self::Own(tokens) => tokens.bind(py).as_any(),
            Self::Other(tokens) => tokens.bind(py).as_any(),
        };
        let chain = py.import("itertools")?.getattr("chain")?;
        chain.call1(((odd,), rest))
    }
}

/// The type and the text of an ordinary token.
fn parts<'py>(item: &Bound<'py, PyAny>) -> Option<(Bound<'py, PyAny>, Bound<'py, PyString>)> {
    let parts = item.cast_exact::<PyTuple>().ok()?;
    let (kind, value): (Bound<'py, PyAny>, Bound<'py, PyAny>) = parts.extract().ok()?;
    Some((kind, value.cast_into_exact().ok()?))
}
