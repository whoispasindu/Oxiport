//! `Container.as_string` and what it uses.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyString};

use super::MOST_DEEP;
use super::parts::{Parts, has_break};
use crate::library::Library;
use crate::live::{Class, exact, flag, get, list, map, pair, place, text};
use crate::stop::{Stop, Watch};

/// A key with the names of the tables around it, in pieces.
type Name<'py> = Vec<Bound<'py, PyString>>;

pub(super) struct Writer<'l, 'py> {
    pub py: Python<'py>,
    pub library: &'l Library,
    pub parts: Parts<'py>,
    pub watch: Watch,
    pub depth: usize,
}

/// What stands around an item.
pub(super) struct Trivia<'py> {
    pub indent: Bound<'py, PyString>,
    pub comment_ws: Bound<'py, PyString>,
    pub comment: Bound<'py, PyString>,
    pub trail: Bound<'py, PyString>,
}

/// Writes a document or another container.
pub fn document<'py>(
    library: &Library,
    container: &Bound<'py, PyAny>,
) -> Result<Bound<'py, PyAny>, Stop> {
    let py = container.py();
    let mut writer = Writer {
        py,
        library,
        parts: Parts::new(py),
        watch: Watch::default(),
        depth: 0,
    };
    for entry in list(container, intern!(py, "_body"))?.iter() {
        let (key, item) = pair(entry)?;
        writer.entry(&key, &item, 0, None, None)?;
    }
    Ok(writer.parts.join()?)
}

/// The names that a table gives to what is in it.
#[derive(Clone, Copy)]
struct Names<'n, 'py> {
    /// Before the names of other tables.
    outer: &'n Name<'py>,
    /// Whether a table that a key with dots made goes without the name.
    is_dropped: bool,
    /// Whether these are the names in an array of tables, where no line breaks are added.
    is_aot: bool,
}

impl<'py> Writer<'_, 'py> {
    pub(super) fn trivia(&self, item: &Bound<'py, PyAny>) -> Result<Trivia<'py>, Stop> {
        let py = self.py;
        let trivia = get(item, intern!(py, "_trivia"))?;
        if !trivia.get_type().is(&self.library.trivia) {
            return Err(Stop::NotMine);
        }
        Ok(Trivia {
            indent: text(&trivia, intern!(py, "indent"))?,
            comment_ws: text(&trivia, intern!(py, "comment_ws"))?,
            comment: text(&trivia, intern!(py, "comment"))?,
            trail: text(&trivia, intern!(py, "trail"))?,
        })
    }

    /// One turn of the loops over the body of a container. `start` is where the text of the container began.
    fn entry(
        &mut self,
        key: &Bound<'py, PyAny>,
        item: &Bound<'py, PyAny>,
        start: usize,
        names: Option<Names<'_, 'py>>,
        prefix: Option<&Name<'py>>,
    ) -> Result<(), Stop> {
        self.watch.step(self.py)?;
        let class = self.library.class(item)?;
        if key.is_none() {
            return match class {
                Class::Whitespace | Class::Comment | Class::Null => self.value(item, class),
                _ => Err(Stop::NotMine),
            };
        }
        if !key.get_type().is(&self.library.key) {
            return Err(Stop::NotMine);
        }
        match class {
            Class::Table | Class::Aot => self.section(key, item, class, start, names),
            Class::Whitespace => Err(Stop::NotMine),
            _ => self.pair(key, item, class, prefix),
        }
    }

    /// `Container._render_simple_item` with a key.
    fn pair(
        &mut self,
        key: &Bound<'py, PyAny>,
        item: &Bound<'py, PyAny>,
        class: Class,
        prefix: Option<&Name<'py>>,
    ) -> Result<(), Stop> {
        let py = self.py;
        let trivia = self.trivia(item)?;
        self.parts.push(&trivia.indent);
        if let Some(prefix) = prefix {
            self.parts.extend(prefix);
            self.parts.push(intern!(py, "."));
        }
        self.parts.push(&text(key, intern!(py, "_original"))?);
        self.parts.push(&text(key, intern!(py, "sep"))?);
        self.value(item, class)?;
        self.parts.push(&trivia.comment_ws);
        self.parts.push(&trivia.comment);
        self.parts.push(&trivia.trail);
        Ok(())
    }

    fn section(
        &mut self,
        key: &Bound<'py, PyAny>,
        item: &Bound<'py, PyAny>,
        class: Class,
        start: usize,
        names: Option<Names<'_, 'py>>,
    ) -> Result<(), Stop> {
        let trivia = self.trivia(item)?;
        let is_aot = names.is_some_and(|names| names.is_aot);
        if !is_aot && self.parts.is_open(start)? && !has_break(&trivia.indent)? {
            self.parts.push(intern!(self.py, "\n"));
        }
        self.depth += 1;
        if self.depth > MOST_DEEP {
            return Err(Stop::NotMine);
        }
        if class == Class::Table {
            self.table(key, item, &trivia, names)?;
        } else {
            self.aot(key, item, names)?;
        }
        self.depth -= 1;
        Ok(())
    }

    /// The name of a key inside of another table.
    fn name(&self, key: &Bound<'py, PyAny>, outer: Option<&Name<'py>>) -> Result<Name<'py>, Stop> {
        let mut name = Vec::new();
        if let Some(outer) = outer {
            name.extend_from_slice(outer);
            name.push(intern!(self.py, ".").clone());
        }
        name.push(text(key, intern!(self.py, "_original"))?);
        Ok(name)
    }

    fn is_dotted(&self, key: &Bound<'py, PyAny>) -> Result<bool, Stop> {
        flag(key, intern!(self.py, "_dotted"))
    }

    /// `Container._render_table`.
    fn table(
        &mut self,
        key: &Bound<'py, PyAny>,
        table: &Bound<'py, PyAny>,
        trivia: &Trivia<'py>,
        names: Option<Names<'_, 'py>>,
    ) -> Result<(), Stop> {
        let py = self.py;
        let is_dotted = self.is_dotted(key)?;
        let container = self.library.inner(table)?;
        let is_super = self.is_super(table, &container)?;
        let outer = names.filter(|names| !(names.is_dropped && is_dotted && is_super));
        let shown = get(table, intern!(py, "display_name"))?;
        let mut name = self.name(key, outer.map(|names| names.outer))?;
        if !shown.is_none() {
            name = vec![exact(shown)?];
        }
        let start = self.parts.len();
        let body = list(&container, intern!(py, "_body"))?;
        if !is_super || (!is_dotted && self.needs_header(&container)?) {
            let is_element = flag(table, intern!(py, "_is_aot_element"))?;
            self.header(&name, trivia, is_element);
            if !has_break(&trivia.trail)?
                && container
                    .cast::<PyDict>()
                    .is_ok_and(|dict| !dict.is_empty())
            {
                self.parts.push(intern!(py, "\n"));
            }
        } else if trivia.indent.to_cow().is_ok_and(|indent| indent == "\n") {
            self.parts.push(&trivia.indent);
        }
        let names = Names {
            outer: &name,
            is_dropped: !is_dotted,
            is_aot: false,
        };
        for entry in body.iter() {
            let (key, item) = pair(entry)?;
            self.entry(&key, &item, start, Some(names), is_dotted.then_some(&name))?;
        }
        Ok(())
    }

    fn header(&mut self, name: &Name<'py>, trivia: &Trivia<'py>, is_element: bool) {
        let py = self.py;
        let (open, close) = if is_element {
            (intern!(py, "[["), intern!(py, "]]"))
        } else {
            (intern!(py, "["), intern!(py, "]"))
        };
        self.parts.push(&trivia.indent);
        self.parts.push(open);
        self.parts.extend(name);
        self.parts.push(close);
        self.parts.push(&trivia.comment_ws);
        self.parts.push(&trivia.comment);
        self.parts.push(&trivia.trail);
    }

    /// `Table.is_super_table`.
    fn is_super(
        &self,
        table: &Bound<'py, PyAny>,
        container: &Bound<'py, PyAny>,
    ) -> Result<bool, Stop> {
        let py = self.py;
        let known = get(table, intern!(py, "_is_super_table"))?;
        if !known.is_none() {
            return Ok(exact::<PyBool>(known)?.is_true());
        }
        let map = map(container)?;
        let count = container.cast::<PyDict>().map_err(PyErr::from)?.len();
        if count != map.len() {
            return Err(Stop::NotMine);
        }
        let body = list(container, intern!(py, "_body"))?;
        for value in map.values() {
            let (key, item) = pair(body.get_item(place(value)?)?)?;
            let is_table = matches!(self.library.class(&item)?, Class::Table | Class::Aot);
            if !is_table || key.is_none() || self.is_dotted(&key)? {
                return Ok(false);
            }
        }
        Ok(count > 0)
    }

    /// Whether a table that has only a name for others still needs its own line, the rest of `_emits_header`.
    fn needs_header(&self, container: &Bound<'py, PyAny>) -> Result<bool, Stop> {
        for entry in list(container, intern!(self.py, "_body"))?.iter() {
            let (key, item) = pair(entry)?;
            match self.library.class(&item)? {
                Class::Table if !key.is_none() && self.is_dotted(&key)? => return Ok(true),
                Class::Table | Class::Aot | Class::Whitespace | Class::Null => {}
                _ => return Ok(true),
            }
        }
        Ok(false)
    }

    /// `Container._render_aot`. The original writes an array without tables in another place.
    fn aot(
        &mut self,
        key: &Bound<'py, PyAny>,
        aot: &Bound<'py, PyAny>,
        names: Option<Names<'_, 'py>>,
    ) -> Result<(), Stop> {
        let py = self.py;
        let name = self.name(key, names.map(|names| names.outer))?;
        let tables = list(aot, intern!(py, "_body"))?;
        if tables.is_empty() {
            return Err(Stop::NotMine);
        }
        for table in tables.iter() {
            if self.library.class(&table)? != Class::Table {
                return Err(Stop::NotMine);
            }
            let trivia = self.trivia(&table)?;
            self.header(&name, &trivia, true);
            let names = Names {
                outer: &name,
                is_dropped: true,
                is_aot: true,
            };
            let start = self.parts.len();
            let container = self.library.inner(&table)?;
            for entry in list(&container, intern!(py, "_body"))?.iter() {
                let (key, item) = pair(entry)?;
                self.entry(&key, &item, start, Some(names), None)?;
            }
        }
        Ok(())
    }
}
