//! The classes of the library.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::build;
use crate::parse;
use crate::stop::{finish, finish_live};
use crate::{unwrap, write};

/// From how many bytes on other threads may run while Rust reads a text.
const LONG: usize = 20_000;

macro_rules! library {
    ($($field:ident: $name:literal,)*) => {
        /// The classes and functions of the Python code, and the functions that work with them.
        #[pyclass(frozen, module = "oxiport_tomlkit._core")]
        #[derive(Debug)]
        pub struct Library {
            $(pub $field: Py<PyAny>,)*
        }

        impl Library {
            fn find(names: &Bound<'_, PyDict>) -> PyResult<Self> {
                Ok(Self { $($field: names.as_any().get_item($name)?.unbind(),)* })
            }

            fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
                $(visit.call(&self.$field)?;)*
                Ok(())
            }
        }
    };
}

library! {
    aot: "AoT",
    array: "Array",
    bool: "Bool",
    comment: "Comment",
    container: "Container",
    date: "Date",
    date_time: "DateTime",
    document: "TOMLDocument",
    float: "Float",
    group: "_ArrayItemGroup",
    inline_table: "InlineTable",
    integer: "Integer",
    key: "SingleKey",
    null: "Null",
    proxy: "OutOfOrderTableProxy",
    string: "String",
    table: "Table",
    time: "Time",
    trivia: "Trivia",
    whitespace: "Whitespace",
    item: "item",
    error: "TOMLKitError",
    read_moment: "parse_rfc3339",
    key_bare: "Bare",
    key_basic: "Basic",
    key_literal: "Literal",
    basic: "SLB",
    long_basic: "MLB",
    literal: "SLL",
    long_literal: "MLL",
    new_object: "object",
    new_dict: "dict",
    new_list: "list",
    new_str: "str",
    new_int: "int",
    new_float: "float",
    int: "to_int",
}

#[pymethods]
impl Library {
    #[new]
    fn new(names: &Bound<'_, PyDict>) -> PyResult<Self> {
        Self::find(names)
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.traverse(&visit)
    }

    /// Reads a document. Gives nothing if the original code has to do it.
    fn parse<'py>(&self, text: &Bound<'py, PyString>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = text.py();
        let Ok(text) = text.to_cow() else {
            return Ok(None);
        };
        let read = if text.len() < LONG {
            parse::parse(&text)
        } else {
            py.detach(|| parse::parse(&text))
        };
        finish(read.and_then(|(tree, root)| build::document(py, self, &tree, root)))
    }

    /// Whether a container has many items, so that Rust is faster in spite of the checks before its work.
    fn is_large(&self, container: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(
            finish_live(self.error.bind(container.py()), unwrap::is_large(container))?
                .unwrap_or(false),
        )
    }

    /// `Container.as_string`. Gives nothing if the original code has to do it.
    fn write<'py>(&self, container: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish_live(
            self.error.bind(container.py()),
            write::document(self, container),
        )
    }

    /// `item(data).as_string()`. Gives nothing if the original code has to do it.
    fn write_plain(&self, data: &Bound<'_, PyDict>, is_sorted: bool) -> PyResult<Option<String>> {
        finish_live(
            self.error.bind(data.py()),
            write::plain(self, data, is_sorted),
        )
    }

    /// `Container.unwrap`. Gives nothing if the original code has to do it.
    fn unwrap<'py>(&self, container: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyDict>>> {
        finish_live(
            self.error.bind(container.py()),
            unwrap::document(self, container),
        )
    }
}
