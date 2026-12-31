//! Entry points for parsing, printing and stripping GraphQL source.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt, PyString, PyTuple};

use crate::bindings::Road;
use crate::names::Names;
use crate::parser::Options;
use crate::stop::{Found, Stop::NotMine, finish};
use crate::token::Limits;
use crate::{build, lexer, parser, printer, strip};

#[derive(Debug)]
struct Core {
    names: Names,
    parse: Road,
    print: Road,
    strip: Road,
}

#[pyclass(module = "oxiport_graphql._core")]
#[derive(Debug)]
pub struct Library(Option<Core>);

#[pymethods]
impl Library {
    #[new]
    fn new(
        ast: &Bound<'_, PyAny>,
        parser: &Bound<'_, PyAny>,
        same: &Bound<'_, PyAny>,
        parse: &Bound<'_, PyAny>,
        print: &Bound<'_, PyAny>,
        strip: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self(Some(Core {
            names: Names::new(ast, parser)?,
            parse: Road::new(same, parse)?,
            print: Road::new(same, print)?,
            strip: Road::new(same, strip)?,
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.names.traverse(&visit)?;
            core.parse.traverse(&visit)?;
            core.print.traverse(&visit)?;
            core.strip.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    #[pyo3(signature = (*args))]
    fn parse<'py>(&self, args: &Bound<'py, PyTuple>) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(
            self.0
                .as_ref()
                .ok_or(NotMine)
                .and_then(|core| core.parse(args)),
        )
    }

    fn print_ast(
        &self,
        ast: &Bound<'_, PyAny>,
        max_indent_depth: &Bound<'_, PyAny>,
    ) -> PyResult<Option<String>> {
        finish(self.0.as_ref().ok_or(NotMine).and_then(|core| {
            core.print.check(ast.py())?;
            let depth = if max_indent_depth.is_none() {
                usize::MAX
            } else {
                let depth = max_indent_depth
                    .cast_exact::<PyInt>()
                    .map_err(|_| NotMine)?
                    .extract::<isize>()
                    .map_err(|_| NotMine)?;
                usize::try_from(depth).unwrap_or_default()
            };
            printer::print(&core.names, ast, depth)
        }))
    }

    fn strip_ignored_characters(&self, source: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
        finish(self.0.as_ref().ok_or(NotMine).and_then(|core| {
            let py = source.py();
            core.strip.check(py)?;
            let body = core.names.body(source)?;
            let text = body.to_cow().map_err(|_| NotMine)?;
            long(py, text.len(), || strip::compact(&text))
        }))
    }
}

pub fn long<T: Send>(py: Python<'_>, size: usize, work: impl FnOnce() -> T + Send) -> T {
    if size > 4096 { py.detach(work) } else { work() }
}

fn flag(obj: Bound<'_, PyAny>) -> Found<bool> {
    Ok(obj.cast_exact::<PyBool>().map_err(|_| NotMine)?.is_true())
}

fn limit(obj: Bound<'_, PyAny>) -> Found<usize> {
    if obj.is_none() {
        return Ok(usize::MAX);
    }
    obj.cast_exact::<PyInt>()
        .map_err(|_| NotMine)?
        .extract::<usize>()
        .map_err(|_| NotMine)
}

impl Core {
    fn parse<'py>(&self, args: &Bound<'py, PyTuple>) -> Found<Bound<'py, PyAny>> {
        let py = args.py();
        self.parse.check(py)?;
        if args.len() != 9 {
            return Err(NotMine);
        }
        let kind = args.get_item(0)?;
        let kind = kind
            .cast_exact::<PyString>()
            .map_err(|_| NotMine)?
            .to_cow()
            .map_err(|_| NotMine)?;
        let source = args.get_item(1)?;
        let no_location = flag(args.get_item(2)?)?;
        let options = Options {
            fragments: flag(args.get_item(4)?)?,
            empty: flag(args.get_item(5)?)?,
        };
        let limits = Limits {
            total: limit(args.get_item(3)?)?,
            lexical: limit(args.get_item(6)?)?,
            comments: limit(args.get_item(7)?)?,
            length: limit(args.get_item(8)?)?,
        };
        let body = self.names.body(&source)?;
        let text = body.to_cow().map_err(|_| NotMine)?;
        let (tokens, nodes) = long(py, text.len(), || -> Found<_> {
            let tokens = lexer::scan(&text, limits)?;
            let nodes = parser::run(&kind, &tokens, options)?;
            Ok((tokens, nodes))
        })?;
        if text.len() > 4096 {
            self.parse.check(py)?;
            if !self.names.body(&source)?.is(&body) {
                return Err(NotMine);
            }
        }
        build::make(&self.names, &source, &tokens, &nodes, no_location)
    }
}
