//! What Python can call.

use std::cell::Cell;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyList, PyString, PyTuple};

use crate::build::Builder;
use crate::group::{Layout, Part, Tokens};
use crate::guard::Guard;
use crate::nodes::Class;
use crate::scan::{clean, scan};
use crate::stop::{Found, Stop, finish};
use crate::write::{self, flag};

/// From how many bytes on other threads may run while Rust reads a text.
const LONG: usize = 20_000;

/// The classes of the library.
#[pyclass(frozen, module = "oxiport_tinycss2._core")]
#[derive(Debug)]
pub struct Library {
    classes: Vec<Py<PyAny>>,
    guard: Guard,
    /// `object.__new__`, and what it needs to make an object of each class.
    new: Py<PyAny>,
    arguments: Vec<Py<PyTuple>>,
}

/// One call from Python.
pub struct Job<'l, 'py> {
    pub py: Python<'py>,
    library: &'l Library,
    is_read: bool,
    /// The classes that are known to be as they were, one bit each.
    checked: Cell<u32>,
}

impl<'l, 'py> Job<'l, 'py> {
    fn new(py: Python<'py>, library: &'l Library, is_read: bool) -> Found<Self> {
        library.guard.check_nodes(py)?;
        Ok(Self {
            py,
            library,
            is_read,
            checked: Cell::new(0),
        })
    }

    /// Checks a class before its first use.
    fn class(&self, name: Class) -> Found<()> {
        let at = name as usize;
        let class = self.library.classes.get(at).ok_or(Stop::NotMine)?;
        let class = class.bind(self.py);
        if self.checked.get() & (1 << at) == 0 {
            self.library.guard.check_class(class, name, self.is_read)?;
            self.checked.set(self.checked.get() | 1 << at);
        }
        Ok(())
    }

    /// An object without attributes.
    pub fn blank(&self, class: Class) -> Found<Bound<'py, PyAny>> {
        self.class(class)?;
        let arguments = self.library.arguments.get(class as usize);
        let arguments = arguments.ok_or(Stop::NotMine)?.bind(self.py);
        Ok(self.library.new.bind(self.py).call1(arguments)?)
    }

    /// The class of an object. Other classes are for the original code.
    pub fn class_of(&self, node: &Bound<'py, PyAny>) -> Found<Class> {
        let own = node.get_type_ptr().cast();
        let class = Class::ALL
            .into_iter()
            .zip(&self.library.classes)
            .find_map(|(class, object)| (object.as_ptr() == own).then_some(class))
            .ok_or(Stop::NotMine)?;
        self.class(class)?;
        Ok(class)
    }
}

/// A job that writes CSS.
fn writing<'l, 'py>(py: Python<'py>, library: &'l Library) -> Found<Job<'l, 'py>> {
    library.guard.check_writing(py)?;
    Job::new(py, library, false)
}

/// Reads text, or takes the tokens of a list, and gives them to `work`.
fn read<'py, T>(
    library: &Library,
    input: &Bound<'py, PyAny>,
    is_without_comments: &Bound<'py, PyAny>,
    work: impl FnOnce(Builder<'_, 'py>, Vec<Bound<'py, PyAny>>) -> Found<T>,
) -> PyResult<Option<T>> {
    let py = input.py();
    let go = || {
        let is_without_comments = flag(is_without_comments)?;
        if let Ok(list) = input.cast_exact::<PyList>() {
            let builder = Builder::new(Job::new(py, library, true)?);
            return work(builder, list.iter().collect());
        }
        library.guard.check_tokens(py)?;
        let text = input
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?
            .to_cow()
            .map_err(|_| Stop::NotMine)?;
        let mut builder = Builder::new(Job::new(py, library, true)?);
        let text = clean(&text);
        let tokens = if text.len() < LONG {
            scan(&text, is_without_comments)
        } else {
            py.detach(|| scan(&text, is_without_comments))
        }?;
        let values = builder.tokens(&tokens)?;
        work(builder, values)
    };
    finish(go())
}

fn read_one<'py>(
    library: &Library,
    input: &Bound<'py, PyAny>,
    is_without_comments: &Bound<'py, PyAny>,
    find: impl FnOnce(Tokens<'_>) -> Part,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    read(library, input, is_without_comments, |builder, values| {
        library.guard.check_parts(input.py())?;
        let kinds = builder.kinds(&values)?;
        builder.part(&values, find(Tokens::new(&kinds)))
    })
}

#[pymethods]
impl Library {
    /// `modules` are the names in `ast.py`, `serializer.py`, `tokenizer.py` and `parser.py`.
    #[new]
    fn new(
        modules: [Bound<'_, PyAny>; 4],
        is_same: &Bound<'_, PyAny>,
        new: Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let [ast, ..] = &modules;
        let classes: Vec<_> = Class::ALL
            .iter()
            .map(|class| ast.get_item(class.name()))
            .collect::<PyResult<_>>()?;
        Ok(Self {
            guard: Guard::new(&modules, &classes, is_same)?,
            arguments: classes
                .iter()
                .map(|class| Ok(PyTuple::new(class.py(), [class])?.unbind()))
                .collect::<PyResult<_>>()?,
            classes: classes.into_iter().map(Bound::unbind).collect(),
            new: new.unbind(),
        })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        for class in &self.classes {
            visit.call(class)?;
        }
        self.guard.traverse(&visit)?;
        visit.call(&self.new)
    }

    /// `parse_component_value_list`. Like all functions here, it gives nothing if the original code has to do it.
    fn values<'py>(
        &self,
        css: &Bound<'py, PyAny>,
        is_without_comments: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        let py = css.py();
        if css.is_exact_instance_of::<PyList>() {
            return Ok(None);
        }
        read(self, css, is_without_comments, |_, values| {
            Ok(PyList::new(py, values)?)
        })
    }

    fn one_value<'py>(
        &self,
        input: &Bound<'py, PyAny>,
        is_without_comments: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        read_one(self, input, is_without_comments, |tokens| {
            tokens.one_value()
        })
    }

    fn one_declaration<'py>(
        &self,
        input: &Bound<'py, PyAny>,
        is_without_comments: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        read_one(self, input, is_without_comments, |tokens| {
            tokens.one_declaration()
        })
    }

    fn one_rule<'py>(
        &self,
        input: &Bound<'py, PyAny>,
        is_without_comments: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        read_one(self, input, is_without_comments, |tokens| tokens.one_rule())
    }

    /// `parse_stylesheet`, `parse_rule_list`, `parse_declaration_list` or `parse_blocks_contents`.
    fn parts<'py>(
        &self,
        layout: &str,
        input: &Bound<'py, PyAny>,
        is_without_comments: &Bound<'py, PyAny>,
        is_without_space: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        let layout = match layout {
            "stylesheet" => Layout::Stylesheet,
            "rules" => Layout::Rules,
            "declarations" => Layout::Declarations,
            _ => Layout::Contents,
        };
        read(self, input, is_without_comments, |mut builder, values| {
            let (is_without_comments, is_without_space) =
                (flag(is_without_comments)?, flag(is_without_space)?);
            self.guard.check_parts(input.py())?;
            let kinds = builder.kinds(&values)?;
            let mut tokens = Tokens::new(&kinds);
            let made = PyList::empty(input.py());
            while let Some(part) = tokens.next_part(layout, is_without_comments, is_without_space) {
                builder.watch.step()?;
                made.append(builder.part(&values, part)?)?;
            }
            Ok(made)
        })
    }

    /// `serialize`.
    fn write(&self, nodes: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
        finish(writing(nodes.py(), self).and_then(|job| write::nodes(&job, nodes)))
    }

    /// `Node.serialize`.
    fn write_node(&self, node: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
        finish(writing(node.py(), self).and_then(|job| write::node(&job, node)))
    }

    /// `serialize_identifier`.
    fn write_identifier(&self, value: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
        finish(writing(value.py(), self).and_then(|_| write::identifier(value)))
    }
}
