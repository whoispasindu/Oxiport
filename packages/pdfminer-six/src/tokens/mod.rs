//! Consume one buffer, returning control at a keyword or an incomplete token.
pub mod content;
mod scan;
mod symbols;

use crate::guard::Guard;
use crate::stop::{Found, Stop, Watch, finish};
use pyo3::IntoPyObjectExt;
use pyo3::types::{PyBool, PyBytes, PyDict, PyList, PyString, PyTuple};
use pyo3::{intern, prelude::*};
use scan::{Kind, Word};

type Object<'py> = Bound<'py, PyAny>;

use symbols::Symbols;

struct Stack<'py> {
    parser: Object<'py>,
    symbols: Symbols<'py>,
    state: Bound<'py, PyDict>,
    context: Bound<'py, PyList>,
    entries: Bound<'py, PyList>,
    special: Bound<'py, PyTuple>,
}

impl<'py> Stack<'py> {
    fn dictionary(&self) -> Found<Bound<'py, PyDict>> {
        if !self.entries.len().is_multiple_of(2) {
            return Err(Stop::NotMine);
        }
        let dict = PyDict::new(self.parser.py());
        let mut watch = Watch::default();
        let mut pairs = self.entries.iter();
        while let (Some(key), Some(value)) = (pairs.next(), pairs.next()) {
            watch.step()?;
            let value = item(&value)?;
            if !value.is_none() {
                let key = item(&key)?;
                if !key.get_type().is(&self.symbols.literal) {
                    return Err(Stop::NotMine);
                }
                let name = key
                    .getattr(intern!(key.py(), "name"))
                    .map_err(|_| Stop::NotMine)?;
                if !name.is_exact_instance_of::<PyString>() {
                    return Err(Stop::NotMine);
                }
                dict.set_item(name, value)?;
            }
        }
        Ok(dict)
    }

    fn close(&self, kind: &str) -> Found<()> {
        let py = self.parser.py();
        if self.context.is_empty() || !self.parser.getattr(intern!(py, "curtype"))?.eq(kind)? {
            return Err(Stop::NotMine);
        }
        let frame = self
            .context
            .get_item(self.context.len().saturating_sub(1))?;
        let frame = frame.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
        if frame.len() != 3 || !frame.get_item(2)?.is_exact_instance_of::<PyList>() {
            return Err(Stop::NotMine);
        }
        let value = if kind == "d" {
            self.dictionary()?.into_any()
        } else {
            let list = PyList::empty(py);
            let mut watch = Watch::default();
            for pair in self.entries.iter() {
                watch.step()?;
                list.append(item(&pair)?)?;
            }
            list.into_any()
        };
        self.context
            .del_item(self.context.len().saturating_sub(1))?;
        self.state
            .set_item(intern!(py, "curtype"), frame.get_item(1)?)?;
        let entries = frame.get_item(2)?;
        self.state.set_item(intern!(py, "curstack"), &entries)?;
        entries
            .cast_exact::<PyList>()
            .map_err(|_| Stop::NotMine)?
            .append((frame.get_item(0)?, value))?;
        Ok(())
    }

    fn consume(&mut self, word: &Word<'_>, start: usize, end: usize) -> Found<Option<Object<'py>>> {
        let py = self.parser.py();
        let pos = start.into_bound_py_any(py)?;
        let raw = PyBytes::new(py, &word.raw);
        let mut result = None;
        if word.single || matches!(word.kind, Kind::Keyword) && !self.special.is_empty() {
            self.symbols.check(&raw)?;
        }
        match word.kind {
            Kind::Skip => {}
            Kind::Open(k) => {
                self.parser
                    .call_method1(intern!(py, "start_type"), (&pos, k))?;
            }
            Kind::Close(k) => self.close(k)?,
            _ => {
                let value = self.symbols.value(word, &raw)?;
                let keyword = matches!(word.kind, Kind::Keyword)
                    && (self.special.is_empty() || self.special.iter().any(|key| key.is(&value)));
                let pair = (&pos, value).into_pyobject(py)?;
                if keyword {
                    result = Some(pair.into_any());
                } else {
                    self.entries.append(pair)?;
                }
            }
        }
        if matches!(word.kind, Kind::Open(_) | Kind::Close(_)) {
            self.entries = self
                .parser
                .getattr(intern!(py, "curstack"))?
                .cast_into_exact()
                .map_err(|_| Stop::NotMine)?;
        }
        self.update(word, &raw, &pos, end)?;
        if result.is_none()
            && !self.special.is_empty()
            && self.context.is_empty()
            && !matches!(word.kind, Kind::Skip)
        {
            self.flush()?;
            result = Some(PyBool::new(py, true).to_owned().into_any());
        }
        Ok(result)
    }

    fn flush(&self) -> Found<()> {
        let py = self.parser.py();
        if self.entries.len() == 1 {
            self.parser
                .getattr(intern!(py, "results"))?
                .cast_exact::<PyList>()
                .map_err(|_| Stop::NotMine)?
                .append(self.entries.get_item(0)?)?;
            self.state
                .set_item(intern!(py, "curstack"), PyList::empty(py))?;
        } else {
            self.parser.call_method0(intern!(py, "flush"))?;
        }
        Ok(())
    }

    fn update(
        &self,
        word: &Word<'_>,
        raw: &Bound<'py, PyBytes>,
        pos: &Object<'py>,
        end: usize,
    ) -> Found<()> {
        let py = self.parser.py();
        self.state.set_item(intern!(py, "charpos"), end)?;
        self.state.set_item(intern!(py, "_curtokenpos"), pos)?;
        if !word.single {
            self.state.set_item(intern!(py, "_curtoken"), raw)?;
            self.state.set_item(
                intern!(py, "_parse1"),
                self.parser.getattr(intern!(py, "_parse_main"))?,
            )?;
        }
        if let Kind::String(oct) = word.kind {
            self.state.set_item(intern!(py, "paren"), 0)?;
            if let Some(oct) = oct {
                self.state
                    .set_item(intern!(py, "oct"), PyBytes::new(py, oct))?;
            }
        }
        Ok(())
    }

    fn read(
        &mut self,
        buf: &[u8],
        base: usize,
        mut i: usize,
        single: &Guard,
        all: &Guard,
    ) -> Found<Object<'py>> {
        let mut watch = Watch::default();
        let initial = i;
        while let Some((skip, word)) = buf.get(i..).and_then(scan::next) {
            watch.step()?;
            if initial == i {
                let flat = !self.special.is_empty()
                    && self.context.is_empty()
                    && matches!(
                        word.kind,
                        Kind::Integer(_) | Kind::Float(_) | Kind::Boolean(_) | Kind::Keyword
                    )
                    && !word.single;
                let guard = if flat { single } else { all };
                guard.check(self.parser.py())?;
            }
            let start = i.checked_add(skip).ok_or(Stop::NotMine)?;
            let end = start.checked_add(word.len).ok_or(Stop::NotMine)?;
            let pos = base.checked_add(start).ok_or(Stop::NotMine)?;
            match self.consume(&word, pos, end) {
                Ok(Some(result)) => return Ok(result),
                Ok(None) => i = end,
                Err(Stop::NotMine) => break,
                Err(err) => return Err(err),
            }
        }
        if initial == i {
            return Err(Stop::NotMine);
        }
        Ok(PyBool::new(self.parser.py(), false).to_owned().into_any())
    }
}

fn item<'py>(pair: &Object<'py>) -> Found<Object<'py>> {
    let t = pair.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
    if t.len() != 2 {
        return Err(Stop::NotMine);
    }
    Ok(t.get_item(1)?)
}

fn parse<'py>(
    parser: Object<'py>,
    state: Bound<'py, PyDict>,
    symbols: &Bound<'py, PyTuple>,
    special: Bound<'py, PyTuple>,
    single: &Guard,
    all: &Guard,
) -> Found<Object<'py>> {
    let py = parser.py();
    let get = |key: &Bound<'py, PyString>| state.get_item(key)?.ok_or(Stop::NotMine);
    let buf = get(intern!(py, "buf"))?
        .cast_into_exact::<PyBytes>()
        .map_err(|_| Stop::NotMine)?;
    let start = get(intern!(py, "charpos"))?
        .extract()
        .map_err(|_| Stop::NotMine)?;
    let base = get(intern!(py, "bufpos"))?
        .extract()
        .map_err(|_| Stop::NotMine)?;
    let mut stack = Stack {
        symbols: Symbols::new(symbols)?,
        context: get(intern!(py, "context"))?
            .cast_into_exact()
            .map_err(|_| Stop::NotMine)?,
        entries: get(intern!(py, "curstack"))?
            .cast_into_exact()
            .map_err(|_| Stop::NotMine)?,
        state,
        parser,
        special,
    };
    stack.read(buf.as_bytes(), base, start, single, all)
}

/// Return a keyword pair, a completed result flag, or a partial progress flag.
#[pyfunction]
pub fn objects<'py>(
    parser: Object<'py>,
    state: Bound<'py, PyDict>,
    symbols: &Bound<'py, PyTuple>,
    special: Bound<'py, PyTuple>,
    single: &Guard,
    all: &Guard,
) -> PyResult<Option<Object<'py>>> {
    finish(parse(parser, state, symbols, special, single, all))
}
