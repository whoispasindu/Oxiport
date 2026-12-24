//! What Python can call.

use std::cell::RefCell;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyInt, PyString, PyTuple};

use crate::build::Builder;
use crate::guard::{Checked, Guard};
use crate::parse::Parser;
use crate::scan::Scanner;
use crate::stop::{Found, Stop, Watch, finish, or_leave};
use crate::tree::{Class, Field};
use crate::write::Writer;

/// From how many bytes on other threads may run while Rust reads a text.
const LONG: usize = 10_000;

/// The largest `indent_level` that a generator may start with.
const WIDEST: i64 = 1_000;

/// How many attributes the objects of the original have by themselves.
const PARSER_NAMES: usize = 5;
const LEXER_NAMES: usize = 9;
const GENERATOR_NAMES: usize = 2;

thread_local! {
    /// The generators whose work the original code does at the moment.
    static LEFT: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// A class, and what `object.__new__` needs to make an object of it.
#[derive(Debug)]
struct Made {
    class: Py<PyAny>,
    arguments: Py<PyTuple>,
}

impl Made {
    fn new(class: Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            arguments: PyTuple::new(class.py(), [&class])?.unbind(),
            class: class.unbind(),
        })
    }
}

/// The classes of the library.
#[pyclass(frozen, module = "oxiport_pycparser._core")]
#[derive(Debug)]
pub struct Library {
    nodes: Vec<Made>,
    /// The classes of the nodes by their address.
    known: Vec<(usize, Class)>,
    fields: Vec<Py<PyString>>,
    place: Made,
    parser: Py<PyAny>,
    lexer: Py<PyAny>,
    generator: Py<PyAny>,
    /// `CGenerator.visit`.
    visit: Py<PyAny>,
    /// The keywords of old C and of C23.
    keywords: [Py<PyAny>; 2],
    guard: Guard,
    /// `object.__new__`.
    new: Py<PyAny>,
}

/// The tree, the names of the first scope, and then the file, the line, the position and the start of the line where
/// the lexer has stopped.
type Read<'py> = (
    Bound<'py, PyAny>,
    Bound<'py, PyDict>,
    Bound<'py, PyAny>,
    i64,
    usize,
    usize,
);

/// Whether an object is of exactly this class and has only so many attributes of its own.
fn check_object(object: &Bound<'_, PyAny>, class: &Py<PyAny>, names: usize) -> Found<()> {
    if object.get_type_ptr().cast() != class.as_ptr() {
        return Err(Stop::NotMine);
    }
    let own = or_leave(object.getattr(intern!(object.py(), "__dict__")))?;
    if or_leave(own.len())? != names {
        return Err(Stop::NotMine);
    }
    Ok(())
}

impl Library {
    pub fn field<'py>(&self, py: Python<'py>, field: Field) -> Found<&Bound<'py, PyString>> {
        let name = self.fields.get(field as usize).ok_or(Stop::NotMine)?;
        Ok(name.bind(py))
    }

    /// A node without attributes.
    pub fn blank<'py>(
        &self,
        py: Python<'py>,
        class: Class,
        checked: &Checked,
    ) -> Found<Bound<'py, PyAny>> {
        self.guard.check_class(py, class, checked)?;
        let made = self.nodes.get(class as usize).ok_or(Stop::NotMine)?;
        Ok(self.new.bind(py).call1(made.arguments.bind(py))?)
    }

    /// A `Coord` without attributes.
    pub fn blank_place<'py>(&self, py: Python<'py>) -> Found<Bound<'py, PyAny>> {
        Ok(self.new.bind(py).call1(self.place.arguments.bind(py))?)
    }

    /// The class of a node. Other classes are for the original code.
    pub fn class_of(&self, node: &Bound<'_, PyAny>, checked: &Checked) -> Found<Class> {
        let own = node.get_type_ptr() as usize;
        let at = self.known.binary_search_by_key(&own, |known| known.0);
        let known = at.ok().and_then(|at| self.known.get(at));
        let (_, class) = known.ok_or(Stop::NotMine)?;
        self.guard.check_class(node.py(), *class, checked)?;
        Ok(*class)
    }

    /// Whether a parser reads C23. Parsers that a program has changed are for the original code.
    fn is_c23(&self, parser: &Bound<'_, PyAny>) -> Found<bool> {
        let py = parser.py();
        check_object(parser, &self.parser, PARSER_NAMES)?;
        let lexer = or_leave(parser.getattr(intern!(py, "clex")))?;
        check_object(&lexer, &self.lexer, LEXER_NAMES)?;
        let dialect = or_leave(parser.getattr(intern!(py, "_dialect")))?;
        let is_c23 = match dialect.cast_exact::<PyString>().map(|name| name.to_cow()) {
            Ok(Ok(name)) if name == "legacy" => false,
            Ok(Ok(name)) if name == "c23" => true,
            _ => return Err(Stop::NotMine),
        };
        let [old, new] = &self.keywords;
        let keywords = or_leave(lexer.getattr(intern!(py, "_keyword_map")))?;
        match or_leave(keywords.eq(if is_c23 { new } else { old }))? {
            true => Ok(is_c23),
            false => Err(Stop::NotMine),
        }
    }

    fn read<'py>(
        &self,
        parser: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
        file: &Bound<'py, PyAny>,
    ) -> Found<Read<'py>> {
        let py = parser.py();
        let text = text.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        let text = text.to_cow().map_err(|_| Stop::NotMine)?;
        self.guard.check_reading(py)?;
        let is_c23 = self.is_c23(parser)?;

        let mut watch = Watch::default();
        let mut scanner = Scanner::new(&text, is_c23);
        let mut work = || {
            scanner.run(&mut watch)?;
            let mut parser = Parser::new(&scanner.tokens, is_c23, &mut watch);
            let root = parser.run()?;
            Ok::<_, Stop>((root, parser.tree, parser.scopes))
        };
        let (root, tree, scopes) = match text.len() < LONG {
            true => work(),
            false => py.detach(work),
        }?;

        let mut files = vec![file.clone()];
        files.extend(
            scanner
                .files
                .iter()
                .map(|name| PyString::new(py, name).into_any()),
        );
        let made = Builder::new(py, self, &tree, &files).run(root, &mut watch)?;
        let names = PyDict::new(py);
        for (name, is_type) in scopes.names() {
            names.set_item(name, is_type)?;
        }
        let last = files.pop().ok_or(Stop::NotMine)?;
        let end = scanner.end();
        Ok((made, names, last, scanner.line, end, scanner.line_start))
    }

    fn write_node(&self, generator: &Bound<'_, PyAny>, node: &Bound<'_, PyAny>) -> Found<String> {
        let py = node.py();
        self.guard.check_writing(py)?;
        check_object(generator, &self.generator, GENERATOR_NAMES)?;
        let get = |name| or_leave(generator.getattr(name));
        let level = get(intern!(py, "indent_level"))?;
        let level = level.cast_exact::<PyInt>().map_err(|_| Stop::NotMine)?;
        let level = or_leave(level.extract::<i64>())?;
        let is_short = get(intern!(py, "reduce_parentheses"))?;
        let is_short = is_short.cast_exact::<PyBool>().map_err(|_| Stop::NotMine)?;
        if level > WIDEST {
            return Err(Stop::NotMine);
        }
        let mut writer = Writer::new(self, level, is_short.is_true());
        writer.node(node)?;
        if writer.indent != level {
            generator.setattr(intern!(py, "indent_level"), writer.indent)?;
        }
        Ok(writer.text)
    }
}

/// Lets the original code do the work, and remembers it as long as that takes.
fn leave<'py>(
    visit: &Bound<'py, PyAny>,
    generator: &Bound<'py, PyAny>,
    node: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let own = generator.as_ptr() as usize;
    LEFT.with_borrow_mut(|left| left.push(own));
    let made = visit.call1((generator, node));
    LEFT.with_borrow_mut(|left| left.pop());
    made
}

#[pymethods]
impl Library {
    /// Gets the names in `c_ast.py`, the classes `Coord`, `CParser`, `CLexer` and `CGenerator`, the keywords of old C
    /// and of C23, and what to watch.
    #[new]
    fn new(
        nodes: &Bound<'_, PyAny>,
        classes: [Bound<'_, PyAny>; 4],
        keywords: [Py<PyAny>; 2],
        watched: [Vec<Bound<'_, PyAny>>; 3],
        is_same: &Bound<'_, PyAny>,
        new: Py<PyAny>,
    ) -> PyResult<Self> {
        let py = nodes.py();
        let [place, parser, lexer, generator] = classes;
        let classes: Vec<_> = Class::ALL
            .iter()
            .map(|class| nodes.get_item(class.name()))
            .collect::<PyResult<_>>()?;
        let addresses = classes.iter().map(|class| class.as_ptr() as usize);
        let mut known: Vec<_> = addresses.zip(Class::ALL.iter().copied()).collect();
        known.sort_unstable_by_key(|known| known.0);
        let intern = |name: &&str| PyString::intern(py, name).unbind();
        Ok(Self {
            guard: Guard::new(watched, &classes, is_same)?,
            nodes: classes
                .into_iter()
                .map(Made::new)
                .collect::<PyResult<_>>()?,
            known,
            fields: Field::NAMES.iter().map(intern).collect(),
            place: Made::new(place)?,
            parser: parser.unbind(),
            lexer: lexer.unbind(),
            visit: generator.getattr("visit")?.unbind(),
            generator: generator.unbind(),
            keywords,
            new,
        })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        for made in self.nodes.iter().chain([&self.place]) {
            visit.call(&made.class)?;
            visit.call(&made.arguments)?;
        }
        let own = [&self.parser, &self.lexer, &self.generator];
        let others = own.into_iter().chain([&self.visit, &self.new]);
        for object in others.chain(&self.keywords) {
            visit.call(object)?;
        }
        self.guard.traverse(&visit)
    }

    /// `CParser.parse`. Gives nothing if the original code has to do it.
    fn parse<'py>(
        &self,
        parser: &Bound<'py, PyAny>,
        text: &Bound<'py, PyAny>,
        file: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Read<'py>>> {
        finish(self.read(parser, text, file))
    }

    /// `CGenerator.visit`. Gives nothing if the original code has to do it and is doing it already.
    fn write<'py>(
        &self,
        generator: &Bound<'py, PyAny>,
        node: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let own = generator.as_ptr() as usize;
        if LEFT.with_borrow(|left| left.contains(&own)) {
            return Ok(None);
        }
        match finish(self.write_node(generator, node))? {
            Some(text) => Ok(Some(PyString::new(node.py(), &text).into_any())),
            None => leave(self.visit.bind(node.py()), generator, node).map(Some),
        }
    }
}
