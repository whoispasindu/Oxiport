//! Text and iterator input with enough history to retry in Python.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyIterator, PyList, PyString, PyTuple};

use crate::stop::{Found, Stop, Watch};

/// Codecs that have no Python callbacks on successful input.
#[derive(Clone, Copy)]
pub enum Codec {
    Text,
    Utf8,
    Ascii,
    Latin1,
}

impl Codec {
    pub fn read(encoding: &Bound<'_, PyAny>, default: bool) -> Found<Self> {
        if encoding.is_none() {
            return Ok(if default { Self::Utf8 } else { Self::Text });
        }
        let name = encoding
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        match name.to_cow().map_err(|_| Stop::NotMine)?.as_ref() {
            "" if default => Ok(Self::Utf8),
            "UTF-8" | "utf-8" | "utf8" | "UTF8" => Ok(Self::Utf8),
            "ascii" | "ASCII" => Ok(Self::Ascii),
            "latin-1" | "latin1" | "iso-8859-1" => Ok(Self::Latin1),
            _ => Err(Stop::NotMine),
        }
    }

    pub fn decode(self, bytes: &[u8]) -> Found<Cow<'_, str>> {
        match self {
            Self::Utf8 => Ok(Cow::Borrowed(
                std::str::from_utf8(bytes).map_err(|_| Stop::NotMine)?,
            )),
            Self::Ascii if bytes.is_ascii() => Ok(Cow::Borrowed(
                std::str::from_utf8(bytes).map_err(|_| Stop::NotMine)?,
            )),
            Self::Latin1 if !bytes.is_ascii() => {
                Ok(Cow::Owned(bytes.iter().copied().map(char::from).collect()))
            }
            Self::Latin1 => Ok(Cow::Borrowed(
                std::str::from_utf8(bytes).map_err(|_| Stop::NotMine)?,
            )),
            _ => Err(Stop::NotMine),
        }
    }
}

/// Reads either the original stream or the lines that StringIO would provide.
pub enum Source<'a, 'py> {
    Text(&'a str),
    Lines {
        iterator: Bound<'py, PyIterator>,
        taken: Vec<Bound<'py, PyAny>>,
        codec: Codec,
    },
}

impl<'py> Source<'_, 'py> {
    pub fn replay(self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        match self {
            Self::Text(_) => Ok(None),
            Self::Lines {
                taken, iterator, ..
            } => {
                let taken = PyList::new(py, taken)?;
                Ok(Some(PyTuple::new(
                    py,
                    [taken.into_any(), iterator.into_any()],
                )?))
            }
        }
    }
}

/// Holds the raw line or the text already in Rust memory.
enum Data<'a, 'py> {
    Text(&'a str),
    String(Bound<'py, PyString>),
    Bytes(Bound<'py, PyBytes>, Codec),
}

/// One line, carrying the original string when it predated parsing.
pub struct Line<'a, 'py> {
    data: Data<'a, 'py>,
    py: Python<'py>,
    pub no: usize,
}

impl<'py> Line<'_, 'py> {
    pub fn text(&self) -> Found<Cow<'_, str>> {
        match &self.data {
            Data::Text(text) => Ok(Cow::Borrowed(text)),
            Data::String(text) => text.to_cow().map_err(|_| Stop::NotMine),
            Data::Bytes(bytes, codec) => {
                let bytes = bytes.as_bytes();
                long(self.py, bytes.len(), || codec.decode(bytes))
            }
        }
    }

    pub fn capture(&self, text: &str, group: &str) -> Bound<'py, PyString> {
        if text.len() == group.len()
            && let Data::String(original) = &self.data
        {
            return original.clone();
        }
        PyString::new(self.py, group)
    }
}

/// Gives up the interpreter for long stretches of work on Rust data.
pub fn long<T: Send>(py: Python<'_>, len: usize, work: impl FnOnce() -> T + Send) -> T {
    if len > 32_768 {
        py.detach(work)
    } else {
        work()
    }
}

/// Numbers the stream as enumerate does, including calls from inside hunks.
pub struct Input<'a, 'py> {
    pub source: Source<'a, 'py>,
    pub py: Python<'py>,
    no: usize,
}

impl<'a, 'py> Input<'a, 'py> {
    pub fn new(source: Source<'a, 'py>, py: Python<'py>) -> Self {
        Self { source, py, no: 0 }
    }

    pub fn next(&mut self, watch: &mut Watch) -> Found<Option<Line<'a, 'py>>> {
        watch.step()?;
        let data = match &mut self.source {
            Source::Text(rest) => {
                if rest.is_empty() {
                    return Ok(None);
                }
                let (line, tail) = split(self.py, rest);
                *rest = tail;
                Data::Text(line)
            }
            Source::Lines {
                iterator,
                taken,
                codec,
            } => {
                let Some(value) = iterator.next().transpose()? else {
                    return Ok(None);
                };
                taken.push(value.clone());
                match codec {
                    Codec::Text => {
                        Data::String(value.cast_into_exact().map_err(|_| Stop::NotMine)?)
                    }
                    _ => Data::Bytes(value.cast_into_exact().map_err(|_| Stop::NotMine)?, *codec),
                }
            }
        };
        self.no = self.no.checked_add(1).ok_or(Stop::NotMine)?;
        Ok(Some(Line {
            data,
            py: self.py,
            no: self.no,
        }))
    }
}

fn split<'a>(py: Python<'_>, rest: &'a str) -> (&'a str, &'a str) {
    let bytes = rest.as_bytes();
    let head = bytes.get(..8192).unwrap_or(bytes);
    let found = head.iter().position(|byte| *byte == b'\n').or_else(|| {
        let tail = bytes.get(head.len()..)?;
        long(py, tail.len(), || {
            tail.iter().position(|byte| *byte == b'\n')
        })
        .map(|at| at + head.len())
    });
    found
        .and_then(|at| rest.split_at_checked(at + 1))
        .unwrap_or((rest, ""))
}

/// Exact streams whose iteration can be replayed without calling user code twice.
#[derive(Debug)]
pub struct Iterators {
    streams: Vec<Py<PyAny>>,
    wrapper: Py<PyAny>,
    buffered: Py<PyAny>,
    file: Py<PyAny>,
    bytes: Py<PyAny>,
}

impl Iterators {
    pub fn new(streams: &Bound<'_, PyTuple>, files: &Bound<'_, PyTuple>) -> PyResult<Self> {
        Ok(Self {
            streams: streams.iter().map(Bound::unbind).collect(),
            wrapper: files.get_item(0)?.unbind(),
            buffered: files.get_item(1)?.unbind(),
            file: files.get_item(2)?.unbind(),
            bytes: files.get_item(3)?.unbind(),
        })
    }

    pub fn open<'py>(&self, input: &Bound<'py, PyAny>) -> Found<Bound<'py, PyIterator>> {
        let kind = input.get_type();
        if kind.is(&self.wrapper) {
            self.check_file(input)?;
        } else if !self.streams.iter().any(|saved| kind.is(saved)) {
            return Err(Stop::NotMine);
        }
        Ok(PyIterator::from_object(input)?)
    }

    /// What a `StringIO` has left, if its lines end at `\n` only. It stays where it is.
    pub fn rest(&self, input: &Bound<'_, PyAny>) -> Found<Option<String>> {
        if !self
            .streams
            .first()
            .is_some_and(|text| input.get_type().is(text))
        {
            return Ok(None);
        }
        let state = input
            .call_method0(pyo3::intern!(input.py(), "__getstate__"))
            .and_then(|state| state.extract::<(String, Option<String>, usize, Py<PyAny>)>());
        let Ok((mut text, Some(end), at, _)) = state else {
            return Ok(None);
        };
        if at > 0 {
            text = text.chars().skip(at).collect();
        }
        Ok((end == "\n" && !text.is_empty()).then_some(text))
    }

    fn check_file(&self, input: &Bound<'_, PyAny>) -> Found<()> {
        let py = input.py();
        let buffer = input
            .getattr(pyo3::intern!(py, "buffer"))
            .map_err(|_| Stop::NotMine)?;
        let kind = buffer.get_type();
        let encoding = input.getattr(pyo3::intern!(py, "encoding"))?;
        if Codec::read(&encoding, false).is_err() && !encoding.eq("cp1252")? {
            return Err(Stop::NotMine);
        }
        if kind.is(&self.buffered) {
            let raw = buffer
                .getattr(pyo3::intern!(py, "raw"))
                .map_err(|_| Stop::NotMine)?;
            if raw.get_type().is(&self.file) {
                return Ok(());
            }
        }
        if kind.is(&self.bytes) || kind.is(&self.file) {
            return Ok(());
        }
        Err(Stop::NotMine)
    }

    pub fn traverse(&self, visit: &pyo3::gc::PyVisit<'_>) -> Result<(), pyo3::gc::PyTraverseError> {
        let files = [&self.wrapper, &self.buffered, &self.file, &self.bytes];
        self.streams
            .iter()
            .chain(files)
            .try_for_each(|kind| visit.call(kind))
    }
}
