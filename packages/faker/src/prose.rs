//! Putting words together into sentences, paragraphs and text.

use std::cell::Cell;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{IntoPyDict, PyList, PyString};

use crate::numbers::around;
use crate::rng::Rng;
use crate::words::{Pool, stored};

/// The settings a sentence is made with.
pub struct Writer<'py> {
    provider: Bound<'py, PyAny>,
    rng: Rng<'py>,
    words: Pool<'py>,
    /// Whether a word that is not an ordinary `str` came up. Its methods can change anything, so from then on every
    /// piece comes from the methods of the provider.
    is_odd: Cell<bool>,
    connector: Bound<'py, PyString>,
    punctuation: Bound<'py, PyString>,
}

impl<'py> Writer<'py> {
    pub fn new(
        provider: &Bound<'py, PyAny>,
        rng: Rng<'py>,
        words: Pool<'py>,
    ) -> PyResult<Option<Self>> {
        let py = provider.py();
        let (Some(connector), Some(punctuation)) = (
            stored(provider, intern!(py, "word_connector"))?,
            stored(provider, intern!(py, "sentence_punctuation"))?,
        ) else {
            return Ok(None);
        };
        let (Ok(connector), Ok(punctuation)) = (
            connector.cast_into_exact::<PyString>(),
            punctuation.cast_into_exact::<PyString>(),
        ) else {
            return Ok(None);
        };
        Ok(Some(Writer {
            provider: provider.clone(),
            is_odd: Cell::new(false),
            rng,
            words,
            connector,
            punctuation,
        }))
    }

    fn note(&self, word: &Bound<'py, PyAny>) {
        if !word.is_exact_instance_of::<PyString>() {
            self.is_odd.set(true);
        }
    }

    /// A setting of the provider: the one read at the start, or the present one after an odd word.
    fn setting(&self, first: &Bound<'py, PyString>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        match self.is_odd.get() {
            true => self.provider.getattr(name),
            false => Ok(first.clone().into_any()),
        }
    }

    fn connector(&self) -> PyResult<Bound<'py, PyAny>> {
        self.setting(&self.connector, "word_connector")
    }

    fn punctuation(&self) -> PyResult<Bound<'py, PyAny>> {
        self.setting(&self.punctuation, "sentence_punctuation")
    }

    /// What a method of the provider gives for the same words.
    fn ask(&self, method: &str) -> PyResult<Bound<'py, PyAny>> {
        let words = [("ext_word_list", self.words.given())];
        let words = words.into_py_dict(self.rng.py())?;
        self.provider.call_method(method, (), Some(&words))
    }

    fn join(
        &self,
        connector: &Bound<'py, PyAny>,
        parts: &Bound<'py, PyList>,
    ) -> PyResult<Bound<'py, PyAny>> {
        connector.call_method1(intern!(self.rng.py(), "join"), (parts,))
    }

    /// `sentence` for a positive number of words.
    pub fn sentence(&self, nb_words: i64, variable: bool) -> PyResult<Bound<'py, PyAny>> {
        let py = self.rng.py();
        let count = if variable {
            around(&self.rng, nb_words)?
        } else {
            nb_words
        };
        let words = self.words.take(&self.rng, count as usize)?;
        let first = words.get_item(0)?;
        self.note(&first);
        let first = first.call_method0(intern!(py, "title"))?;
        words.set_item(0, first)?;
        let sentence = self.join(&self.connector()?, &words)?;
        sentence.add(self.punctuation()?)
    }

    pub fn sentences(&self, nb: i64) -> PyResult<Bound<'py, PyList>> {
        let drawn = PyList::empty(self.rng.py());
        for _ in 0..nb {
            drawn.append(self.next("sentence", || self.sentence(6, true))?)?;
            self.rng.py().check_signals()?;
        }
        Ok(drawn)
    }

    /// The next piece, from Rust or after an odd word from the method of the provider.
    fn next(
        &self,
        method: &str,
        write: impl FnOnce() -> PyResult<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match self.is_odd.get() {
            true => self.ask(method),
            false => write(),
        }
    }

    /// `paragraph` for a positive number of sentences.
    pub fn paragraph(&self, nb: i64, variable: bool) -> PyResult<Bound<'py, PyAny>> {
        let count = if variable { around(&self.rng, nb)? } else { nb };
        let connector = self.connector()?;
        self.join(&connector, &self.sentences(count)?)
    }

    /// One piece that `text` collects, with what goes before it.
    fn piece(&self, limit: i64, first: bool) -> PyResult<Bound<'py, PyAny>> {
        let py = self.rng.py();
        let before = match (first, limit < 100) {
            (true, _) => PyString::new(py, "").into_any(),
            (false, true) => self.connector()?,
            (false, false) => PyString::new(py, "\n").into_any(),
        };
        let piece = if limit < 25 {
            self.next("word", || self.words.one(&self.rng))?
        } else if limit < 100 {
            self.next("sentence", || self.sentence(6, true))?
        } else {
            self.next("paragraph", || self.paragraph(3, true))?
        };
        self.note(&piece);
        before.add(piece)
    }

    /// The pieces of `text`, for a limit of at least 5 characters.
    fn pieces(&self, limit: i64) -> PyResult<Bound<'py, PyList>> {
        let py = self.rng.py();
        loop {
            let pieces = PyList::empty(py);
            let mut size = 0;
            while size < limit {
                let piece = self.piece(limit, size == 0)?;
                size += piece.len()? as i64;
                pieces.append(piece)?;
                py.check_signals()?;
            }
            pieces.del_item(pieces.len().saturating_sub(1))?;
            if !pieces.is_empty() {
                return Ok(pieces);
            }
        }
    }

    pub fn text(&self, limit: i64) -> PyResult<Bound<'py, PyAny>> {
        let py = self.rng.py();
        let pieces = self.pieces(limit)?;
        if limit < 25 {
            let first = pieces.get_item(0)?;
            let initial = first.get_item(0)?.call_method0(intern!(py, "upper"))?;
            let rest = first.get_item(pyo3::types::PySlice::new(py, 1, isize::MAX, 1))?;
            pieces.set_item(0, initial.add(rest)?)?;
            let last = pieces.len() - 1;
            pieces.set_item(last, pieces.get_item(last)?.add(self.punctuation()?)?)?;
        }
        PyString::new(py, "").call_method1(intern!(py, "join"), (pieces,))
    }
}
