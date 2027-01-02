//! Batch complete operations without crossing a stream or interpreting inline data.
use super::{
    Object, Symbols,
    scan::{self, Kind, Word},
};
use crate::stop::{Found, Stop, Watch, finish};
use pyo3::types::{PyBytes, PyDict, PyList, PyString, PyTuple};
use pyo3::{intern, prelude::*};

struct Batch<'py> {
    ops: Bound<'py, PyList>,
    args: Bound<'py, PyList>,
    array: Option<Bound<'py, PyList>>,
    methods: Bound<'py, PyDict>,
    symbols: Symbols<'py>,
    end: usize,
    last: Option<Bound<'py, PyBytes>>,
}

impl<'py> Batch<'py> {
    fn consume(&mut self, word: &Word<'_>, end: usize) -> Found<()> {
        let py = self.ops.py();
        match word.kind {
            Kind::Open("a") if self.array.is_none() => {
                self.symbols.check(&PyBytes::new(py, b"["))?;
                self.array = Some(PyList::empty(py));
            }
            Kind::Close("a") => {
                self.symbols.check(&PyBytes::new(py, b"]"))?;
                self.args.append(self.array.take().ok_or(Stop::NotMine)?)?;
            }
            Kind::Keyword if self.array.is_none() => {
                let key = PyBytes::new(py, &word.raw);
                let method = self.methods.get_item(&key)?.ok_or(Stop::NotMine)?;
                self.symbols.check(&key)?;
                self.ops.append((method, &key, &self.args))?;
                self.args = PyList::empty(py);
                self.last = Some(key);
                self.end = end;
            }
            Kind::Literal if self.array.is_none() => {
                let name = std::str::from_utf8(&word.raw).map_err(|_| Stop::NotMine)?;
                self.args.append(PyString::new(py, name))?;
            }
            Kind::Integer(_)
            | Kind::Float(_)
            | Kind::Boolean(_)
            | Kind::String(_)
            | Kind::Hex(_) => {
                let raw = PyBytes::new(py, &word.raw);
                let value = self.symbols.value(word, &raw)?;
                self.array.as_ref().unwrap_or(&self.args).append(value)?;
            }
            Kind::Skip => {}
            _ => return Err(Stop::NotMine),
        }
        Ok(())
    }

    fn read(mut self, parser: &Object<'py>, buf: &[u8], mut i: usize) -> Found<Bound<'py, PyList>> {
        let py = parser.py();
        let mut watch = Watch::default();
        while let Some((skip, word)) = buf.get(i..).and_then(scan::next) {
            watch.step()?;
            i = i
                .checked_add(skip)
                .and_then(|n| n.checked_add(word.len))
                .ok_or(Stop::NotMine)?;
            match self.consume(&word, i) {
                Ok(()) => {}
                Err(Stop::NotMine) => break,
                Err(e) => return Err(e),
            }
        }
        let last = self.last.ok_or(Stop::NotMine)?;
        parser.setattr(intern!(py, "_curtoken"), last)?;
        parser.setattr(intern!(py, "charpos"), self.end)?;
        Ok(self.ops)
    }
}

#[pyfunction]
pub fn operations<'py>(
    parser: &Object<'py>,
    buf: &Bound<'py, PyBytes>,
    start: usize,
    methods: Bound<'py, PyDict>,
    symbols: &Bound<'py, PyTuple>,
) -> PyResult<Option<Bound<'py, PyList>>> {
    let py = parser.py();
    let batch = Batch {
        ops: PyList::empty(py),
        args: PyList::empty(py),
        array: None,
        methods,
        symbols: Symbols::new(symbols)?,
        end: start,
        last: None,
    };
    finish(batch.read(parser, buf.as_bytes(), start))
}
