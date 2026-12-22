//! Starts another lexer for a part of the text, like `using` does.

use std::collections::HashMap;
use std::ops::Range;

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyDict;

use super::action::Using;
use super::engine::Frame;
use super::table::Table;

/// Lexers that were made before. They are only kept if no Python code of the user can tell.
#[derive(Default)]
pub struct Children(pub HashMap<(usize, usize), Child>);

pub struct Child {
    pub lexer: Py<PyAny>,
    pub table: Py<Table>,
    /// The lexer that it belongs to, which has to stay alive to keep its address.
    pub parent: Py<PyAny>,
}

impl Children {
    /// A frame for a part of the text, or None if only Python can lex it.
    pub fn frame(
        &mut self,
        py: Python<'_>,
        using: &Using,
        parent: &Frame,
        start: usize,
        end: usize,
    ) -> PyResult<Option<Frame>> {
        let key = (
            parent.lexer.as_ptr() as usize,
            std::ptr::from_ref(using) as usize,
        );
        if let Some(child) = self.0.get(&key) {
            let (lexer, table) = (child.lexer.clone_ref(py), child.table.clone_ref(py));
            return Ok(using.start(lexer, table, parent, start..end));
        }
        let Some((lexer, table)) = using.make(parent.lexer.bind(py))? else {
            return Ok(None);
        };
        let is_same = lexer.is(&parent.lexer);
        if table.get().is_pure && (is_same || is_ours(&parent.lexer, py)? && is_ours(&lexer, py)?) {
            let child = Child {
                lexer: lexer.clone_ref(py),
                table: table.clone_ref(py),
                parent: parent.lexer.clone_ref(py),
            };
            self.0.insert(key, child);
        }
        Ok(using.start(lexer, table, parent, start..end))
    }
}

impl Using {
    /// The lexer and its rules, or None if only Python can run them.
    fn make(&self, parent: &Bound<'_, PyAny>) -> PyResult<Option<(Py<PyAny>, Py<Table>)>> {
        let py = parent.py();
        let class = match &self.class {
            Some(class) => class.bind(py).clone(),
            None => parent.get_type().into_any(),
        };
        if self.stack.is_empty() || !is_standard(&class)? {
            return Ok(None);
        }
        let options = self.options.bind(py);
        let lexer = if self.class.is_none() && options.is_empty() {
            parent.clone()
        } else {
            let all = PyDict::new(py);
            all.update(parent.getattr("options")?.cast()?)?;
            all.update(options.as_mapping())?;
            class.call((), Some(&all))?
        };
        let changed = lexer
            .getattr("__dict__")?
            .contains("get_tokens_unprocessed")?;
        let table = if changed { None } else { table_of(&lexer)? };
        Ok(table.map(|table| (lexer.unbind(), table.unbind())))
    }

    fn start(
        &self,
        lexer: Py<PyAny>,
        table: Py<Table>,
        parent: &Frame,
        part: Range<usize>,
    ) -> Option<Frame> {
        Some(Frame {
            stack: table.get().numbers(&self.stack)?,
            below: 0,
            lexer,
            table,
            start: part.start,
            end: part.end,
            at: part.start,
            depth: parent.depth + 1,
            checked: 0,
            has_moved: false,
            text: None,
        })
    }
}

/// Whether the class of a lexer comes with this package.
fn is_ours(lexer: &Py<PyAny>, py: Python<'_>) -> PyResult<bool> {
    let module = lexer.bind(py).get_type().module()?;
    Ok(module.to_cow()?.starts_with("oxiport_pygments."))
}

/// Whether a lexer class uses the main loop of `RegexLexer`.
fn is_standard(class: &Bound<'_, PyAny>) -> PyResult<bool> {
    static STANDARD_LOOP: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let standard = STANDARD_LOOP.import(class.py(), "oxiport_pygments.lexer", "_standard_loop")?;
    let own = class.getattr_opt("get_tokens_unprocessed")?;
    Ok(own.is_some_and(|own| own.is(standard)))
}

/// The prepared rules of a lexer, or None if only Python can run them.
pub fn table_of<'py>(lexer: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, Table>>> {
    static TABLE_OF: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    TABLE_OF
        .import(lexer.py(), "oxiport_pygments.lexer", "_table_of")?
        .call1((lexer,))?
        .extract()
        .map_err(Into::into)
}
