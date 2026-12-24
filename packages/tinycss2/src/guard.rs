//! Notices when a program has changed something that the Rust code repeats.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::nodes::Class;
use crate::stop::{Found, Stop};

/// What `serializer.py` needs to write.
const SERIALIZER: [&str; 4] = [
    "BAD_PAIRS",
    "_serialize_to",
    "serialize_identifier",
    "serialize_name",
];
/// What `serializer.py` needs to show the text of a token.
const SHOWING: [&str; 3] = [
    "_re_string_value",
    "_replacement_string_value",
    "_serialize_string_value_match",
];
const AST: [&str; 6] = [
    "FunctionBlock",
    "ParseError",
    "_serialize_to",
    "ascii_lower",
    "serialize_identifier",
    "serialize_name",
];
const TOKENIZER: [&str; 13] = [
    "_HEX_ESCAPE_RE",
    "_NUMBER_RE",
    "_consume_escape",
    "_consume_ident",
    "_consume_quoted_string",
    "_consume_unicode_range",
    "_consume_url",
    "_is_ident_start",
    "_is_name_start",
    "ascii_lower",
    "serialize_string_value",
    "serialize_url",
    "sys",
];
const PARSER: [&str; 13] = [
    "ParseError",
    "_consume_at_rule",
    "_consume_blocks_content",
    "_consume_declaration_in_list",
    "_consume_qualified_rule",
    "_consume_remnants",
    "_consume_rule",
    "_next_significant",
    "_parse_declaration",
    "_rule_error",
    "_to_token_iterator",
    "chain",
    "parse_component_value_list",
];

/// The characters that a string can not have as they are.
const ESCAPES: [&str; 5] = ["\"", "\\", "\n", "\r", "\x0c"];

/// The names of a module or a class, and what they stood for when the library was loaded.
#[derive(Debug)]
struct Names {
    live: Py<PyAny>,
    saved: Py<PyAny>,
    /// How many names there are. A new one can hide a function of Python itself.
    count: AtomicUsize,
    /// The names that matter, with their values.
    wanted: Vec<(Py<PyString>, Py<PyAny>)>,
}

impl Names {
    fn new(live: &Bound<'_, PyAny>, wanted: &[&str]) -> PyResult<Self> {
        let py = live.py();
        let wanted = wanted
            .iter()
            .map(|name| {
                let name = PyString::intern(py, name);
                Ok((name.clone().unbind(), live.get_item(name)?.unbind()))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            live: live.clone().unbind(),
            saved: live.call_method0("copy")?.unbind(),
            count: AtomicUsize::new(live.len()?),
            wanted,
        })
    }

    fn is_unchanged(&self, py: Python<'_>) -> PyResult<bool> {
        let live = self.live.bind(py);
        for (name, value) in &self.wanted {
            if !live.get_item(name)?.is(value) {
                return Ok(false);
            }
        }
        Ok(live.len()? == self.count.load(Ordering::Relaxed))
    }

    /// Leaves the work to the original code if there is a change. `is_same` tells whether Python itself made it.
    fn check(&self, is_same: &Bound<'_, PyAny>) -> Found<()> {
        let py = is_same.py();
        if matches!(self.is_unchanged(py), Ok(true)) {
            return Ok(());
        }
        if !is_same.call1((&self.live, &self.saved))?.is_truthy()? {
            return Err(Stop::NotMine);
        }
        self.count
            .store(self.live.bind(py).len()?, Ordering::Relaxed);
        Ok(())
    }

    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.live)?;
        visit.call(&self.saved)?;
        for (_, value) in &self.wanted {
            visit.call(value)?;
        }
        Ok(())
    }
}

/// A class and its name in the modules.
#[derive(Debug)]
struct ClassNames {
    names: Names,
    name: Py<PyString>,
}

impl ClassNames {
    fn new(class: &Bound<'_, PyAny>, name: Class) -> PyResult<Self> {
        let wanted: &[&str] = match name {
            Class::Literal => &["type", "__init__", "_serialize_to", "__eq__", "__ne__"],
            _ => &["type", "__init__", "_serialize_to"],
        };
        Ok(Self {
            names: Names::new(&dict(class)?, wanted)?,
            name: PyString::intern(class.py(), name.name()).unbind(),
        })
    }
}

/// Everything that is watched.
#[derive(Debug)]
pub struct Guard {
    ast: Names,
    base: Names,
    serializer: Names,
    showing: Names,
    tokenizer: Names,
    parser: Names,
    escapes: Names,
    pairs: Names,
    classes: Vec<ClassNames>,
    is_same: Py<PyAny>,
}

/// The names of a class.
fn dict<'py>(class: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    class.getattr("__dict__")
}

impl Guard {
    /// `modules` are the names in `ast.py`, `serializer.py`, `tokenizer.py` and `parser.py`.
    pub fn new(
        modules: &[Bound<'_, PyAny>; 4],
        classes: &[Bound<'_, PyAny>],
        is_same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let [ast, serializer, tokenizer, parser] = modules;
        Ok(Self {
            ast: Names::new(ast, &AST)?,
            base: Names::new(&dict(&ast.get_item("Node")?)?, &["__init__"])?,
            serializer: Names::new(serializer, &SERIALIZER)?,
            showing: Names::new(serializer, &SHOWING)?,
            tokenizer: Names::new(tokenizer, &TOKENIZER)?,
            parser: Names::new(parser, &PARSER)?,
            escapes: Names::new(&serializer.get_item("_replacement_string_value")?, &ESCAPES)?,
            pairs: Names::new(&serializer.get_item("BAD_PAIRS")?, &[])?,
            classes: classes
                .iter()
                .zip(Class::ALL)
                .map(|(class, name)| ClassNames::new(class, name))
                .collect::<PyResult<_>>()?,
            is_same: is_same.clone().unbind(),
        })
    }

    /// Checks what all work with nodes needs.
    pub fn check_nodes(&self, py: Python<'_>) -> Found<()> {
        self.ast.check(self.is_same.bind(py))?;
        self.base.check(self.is_same.bind(py))
    }

    /// Checks what writing CSS needs.
    pub fn check_writing(&self, py: Python<'_>) -> Found<()> {
        self.serializer.check(self.is_same.bind(py))?;
        if self.pairs.live.bind(py).len()? != self.pairs.count.load(Ordering::Relaxed) {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    /// Checks what splitting CSS into tokens needs.
    pub fn check_tokens(&self, py: Python<'_>) -> Found<()> {
        self.tokenizer.check(self.is_same.bind(py))?;
        self.showing.check(self.is_same.bind(py))?;
        self.escapes.check(self.is_same.bind(py))
    }

    /// Checks what finding rules and declarations needs.
    pub fn check_parts(&self, py: Python<'_>) -> Found<()> {
        self.parser.check(self.is_same.bind(py))
    }

    /// Checks a class, and that the modules still use it if they need it for reading.
    pub fn check_class(&self, class: &Bound<'_, PyAny>, name: Class, is_read: bool) -> Found<()> {
        let py = class.py();
        let own = self.classes.get(name as usize).ok_or(Stop::NotMine)?;
        own.names.check(self.is_same.bind(py))?;
        let user = match name {
            Class::Declaration | Class::Rule | Class::AtRule => &self.parser,
            _ => &self.tokenizer,
        };
        if is_read && !user.live.bind(py).get_item(&own.name)?.is(class) {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let modules = [&self.ast, &self.base, &self.serializer, &self.tokenizer];
        let others = [&self.showing, &self.parser, &self.escapes, &self.pairs];
        for names in modules.into_iter().chain(others) {
            names.traverse(visit)?;
        }
        for class in &self.classes {
            class.names.traverse(visit)?;
        }
        visit.call(&self.is_same)
    }
}
