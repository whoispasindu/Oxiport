//! The lines of the HTML formatter.

use std::collections::VecDeque;
use std::sync::Arc;

use pyo3::exceptions::PyStopIteration;
use pyo3::prelude::*;
use pyo3::types::PyIterator;
use pyo3::{PyTraverseError, PyVisit};

use super::source::{Next, Source};
use super::styles::{Marks, Styles};
use crate::lex::is_running;

/// Gives the lines of formatted tokens as `(1, line)`.
#[pyclass(module = "oxiport_pygments._core")]
pub struct HtmlLines {
    source: Source,
    styles: Styles,
    lines: Lines,
    /// Called with the rest of the tokens, the open mark and the current line if only Python can format them.
    fallback: Py<PyAny>,
    /// The lines from Python, after an unusual token.
    others: Option<Py<PyIterator>>,
    is_finished: bool,
}

/// The lines that are being written.
struct Lines {
    line_break: String,
    finished: VecDeque<String>,
    line: String,
    /// Whether anything was added to the line, even an empty text.
    is_started: bool,
    /// The marks of the last part.
    marks: Arc<Marks>,
}

#[pymethods]
impl HtmlLines {
    #[new]
    fn new(
        tokens: &Bound<'_, PyAny>,
        styles: Py<PyAny>,
        line_break: String,
        fallback: Py<PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            source: Source::new(tokens)?,
            styles: Styles::new(styles),
            lines: Lines {
                line_break,
                finished: VecDeque::new(),
                line: String::new(),
                is_started: false,
                marks: Arc::default(),
            },
            fallback,
            others: None,
            is_finished: false,
        })
    }

    fn __iter__(this: PyRef<'_, Self>) -> PyRef<'_, Self> {
        this
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        match &self.source {
            Source::Own(tokens) => visit.call(tokens)?,
            Source::Other(tokens) => visit.call(tokens)?,
        }
        visit.call(&self.styles.ask)?;
        visit.call(&self.fallback)?;
        visit.call(&self.others)
    }

    fn __next__<'py>(this: &Bound<'py, Self>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let mut lines = this.try_borrow_mut().map_err(|_| is_running())?;
        lines.next(this.py())
    }

    /// Go on like `__next__`. The value is ignored, as in the original.
    fn send<'py>(
        this: &Bound<'py, Self>,
        _value: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Self::__next__(this)?.ok_or_else(|| PyStopIteration::new_err(()))
    }
}

impl HtmlLines {
    fn next<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        loop {
            if let Some(line) = self.lines.finished.pop_front() {
                return Ok(Some((1, line).into_pyobject(py)?.into_any()));
            }
            if let Some(others) = &self.others {
                return others.bind(py).clone().next().transpose();
            }
            if self.is_finished {
                return Ok(None);
            }
            self.is_finished = true;
            self.is_finished = self.read(py)?;
        }
    }

    /// Format one more token. Return true at the end.
    fn read(&mut self, py: Python<'_>) -> PyResult<bool> {
        let (styles, lines) = (&mut self.styles, &mut self.lines);
        let next = self.source.next(py, |kind, text| {
            lines.add(text, styles.marks(py, kind)?.unwrap_or_default());
            Ok(())
        })?;
        match next {
            Next::Token => Ok(false),
            Next::Done => {
                self.lines.finish();
                Ok(true)
            }
            Next::Odd(item) => {
                let lines = &self.lines;
                let line = lines.is_started.then_some(&lines.line);
                let arguments = (self.source.rest(&item)?, &lines.marks.open, line);
                let others = self.fallback.bind(py).call1(arguments)?;
                self.others = Some(others.try_iter()?.unbind());
                Ok(false)
            }
        }
    }
}

impl Lines {
    fn add(&mut self, text: &str, marks: Arc<Marks>) {
        let mut parts = text.split('\n');
        let mut part = parts.next().unwrap_or_default();
        for next in parts {
            self.add_whole(part, &marks);
            part = next;
        }
        if part.is_empty() {
            return;
        }
        if !self.is_started || marks != self.marks {
            if self.is_started {
                self.line.push_str(&self.marks.close);
            }
            self.line.push_str(&marks.open);
            self.marks = marks;
            self.is_started = true;
        }
        escape(part, &mut self.line);
    }

    /// Add a part that ends its line.
    fn add_whole(&mut self, part: &str, marks: &Marks) {
        let is_same = self.is_started && (part.is_empty() || *marks == *self.marks);
        if self.is_started && !is_same {
            self.line.push_str(&self.marks.close);
        }
        if is_same {
            escape(part, &mut self.line);
            self.line.push_str(&self.marks.close);
        } else if !part.is_empty() {
            self.line.push_str(&marks.open);
            escape(part, &mut self.line);
            self.line.push_str(&marks.close);
        }
        self.end_line();
    }

    fn end_line(&mut self) {
        self.line.push_str(&self.line_break);
        self.finished.push_back(std::mem::take(&mut self.line));
        self.is_started = false;
    }

    fn finish(&mut self) {
        if self.is_started {
            self.line.push_str(&self.marks.close);
            self.end_line();
        }
    }
}

fn escape(text: &str, line: &mut String) {
    let mut rest = text;
    while let Some(at) = rest.find(['&', '<', '>']) {
        let (plain, special) = rest.split_at(at);
        line.push_str(plain);
        line.push_str(match special.as_bytes().first() {
            Some(b'&') => "&amp;",
            Some(b'<') => "&lt;",
            _ => "&gt;",
        });
        rest = special.get(1..).unwrap_or_default();
    }
    line.push_str(rest);
}
