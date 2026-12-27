//! Python entry points. All Python references belong to the home interpreter.

use crate::guard::{Group, Guard};
use crate::stop::{Found, Stop, Watch, finish};
use crate::tokenize::{Batch, Scanner, Token};
use crate::{lines, parse};
use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};

type Object = Py<PyAny>;

pub(crate) struct Data {
    same: Object,
    scan: Guard,
    parser: Guard,
    lines: Guard,
    pub types: Vec<Object>,
    pub classes: Vec<Object>,
    pub token: Object,
    scanner: Object,
    prepare: Object,
    pub driver: Object,
    pub frame: Object,
    grammar: Object,
}

/// Saved definitions shared by the scanner and parser.
#[pyclass(module = "oxiport_parso._core")]
pub(crate) struct Library(Option<Data>);

fn tokens(lines: &Bound<'_, PyAny>, walrus: bool) -> Found<Vec<Token>> {
    let mut watch = Watch::default();
    let mut strings = Vec::new();
    for item in lines
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?
        .iter()
    {
        watch.step()?;
        strings.push(item);
    }
    let input = strings.iter().map(lines::text).collect::<Found<Vec<_>>>()?;
    lines.py().detach(|| {
        let mut scanner = Scanner::new(walrus);
        let mut row = 0i64;
        let mut col = 0;
        for text in input {
            let mut line = text.as_ref();
            watch.step()?;
            row = row.checked_add(1).ok_or(Stop::NotMine)?;
            if row == 1
                && let Some(s) = line.strip_prefix('\u{feff}')
            {
                scanner.prefix.push('\u{feff}');
                line = s;
            }
            col = scanner.line(line, row, 0)?;
        }
        scanner.finish((row, col))?;
        Ok(scanner.tokens)
    })
}

impl Data {
    fn parse<'py>(
        &self,
        grammar: &Bound<'py, PyAny>,
        lines: &Bound<'py, PyAny>,
        recovery: &Bound<'py, PyAny>,
        symbol: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyAny>> {
        let py = grammar.py();
        self.scan.check(self.same.bind(py))?;
        self.parser.check(self.same.bind(py))?;
        let args = self.prepare.bind(py).call1((grammar, recovery, symbol))?;
        if args.is_none() {
            return Err(Stop::NotMine);
        }
        let compiled = args.get_item(0)?;
        let compiled = compiled
            .extract::<PyRef<'_, parse::Compiled>>()
            .map_err(|_| Stop::NotMine)?;
        let input = tokens(lines, args.get_item(2)?.extract()?)?;
        if input.len() >= 8192 {
            self.scan.check(self.same.bind(py))?;
            self.parser.check(self.same.bind(py))?;
        }
        let source = if lines.len()? == 1 {
            Some(lines.get_item(0)?)
        } else {
            None
        };
        parse::run(
            py,
            &compiled,
            &args.get_item(1)?,
            &self.classes,
            input,
            source.as_ref(),
            recovery.extract()?,
        )
    }

    fn stream(&self, parser: &Bound<'_, PyAny>) -> Found<bool> {
        let py = parser.py();
        if !parser.get_type().is(&self.driver)
            || parser.getattr(pyo3::intern!(py, "__dict__"))?.len()? != 7
            || !parser
                .getattr(pyo3::intern!(py, "_pgen_grammar"))?
                .get_type()
                .is(&self.grammar)
        {
            return Err(Stop::NotMine);
        }
        self.parser.check(self.same.bind(py))?;
        self.scan.check(self.same.bind(py))?;
        Ok(true)
    }
}

impl Library {
    fn data(&self) -> Found<&Data> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

#[pymethods]
impl Library {
    #[new]
    fn new(
        same: Bound<'_, PyAny>,
        scan: Group,
        parser: Group,
        types: Vec<Object>,
        classes: Vec<Object>,
        helpers: (Object, Object, Object, Object, Object, Object),
        lines: Group,
    ) -> PyResult<Self> {
        let py = same.py();
        let (token, scanner, prepare, driver, frame, grammar) = helpers;
        Ok(Self(Some(Data {
            same: same.unbind(),
            scan: Guard::new(py, scan)?,
            parser: Guard::new(py, parser)?,
            lines: Guard::new(py, lines)?,
            types,
            classes,
            token,
            scanner,
            prepare,
            driver,
            frame,
            grammar,
        })))
    }

    fn __traverse__(&self, v: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(d) = &self.0 {
            d.scan.traverse(&v)?;
            d.parser.traverse(&v)?;
            d.lines.traverse(&v)?;
            for item in d.types.iter().chain(&d.classes).chain([
                &d.same, &d.token, &d.scanner, &d.prepare, &d.driver, &d.frame, &d.grammar,
            ]) {
                v.call(item)?;
            }
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    fn parse<'py>(
        &self,
        grammar: &Bound<'py, PyAny>,
        lines: &Bound<'py, PyAny>,
        recovery: &Bound<'py, PyAny>,
        symbol: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(
            self.data()
                .and_then(|d| d.parse(grammar, lines, recovery, symbol)),
        )
    }

    fn split_lines<'py>(
        &self,
        value: &Bound<'py, PyAny>,
        keep: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        finish(self.data().and_then(|d| {
            d.lines.check(d.same.bind(value.py()))?;
            lines::run(value, keep)
        }))
    }

    fn original_scanner(&self, py: Python<'_>) -> PyResult<Option<bool>> {
        finish(
            self.data()
                .and_then(|d| d.scan.check(d.same.bind(py)).map(|_| true)),
        )
    }

    fn tokenize<'py>(
        &self,
        version: &Bound<'py, PyAny>,
        collection: &Bound<'py, PyAny>,
        start: &Bound<'py, PyAny>,
        first: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.data().and_then(|d| {
            d.scan.check(d.same.bind(version.py()))?;
            Ok(d.scanner
                .bind(version.py())
                .call1((version, collection, start, first))?)
        }))
    }

    fn line<'py>(
        &self,
        line: &Bound<'py, PyAny>,
        indents: &Bound<'py, PyAny>,
        state: &Bound<'py, PyTuple>,
    ) -> PyResult<Option<Batch<'py>>> {
        finish(self.data().and_then(|d| d.batch(line, indents, state)))
    }

    fn stream(&self, parser: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
        finish(self.data().and_then(|d| d.stream(parser)))
    }

    fn advance(
        &self,
        parser: &Bound<'_, PyAny>,
        token: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        finish(self.data().and_then(|d| parse::advance(d, parser, token)))
    }
}
