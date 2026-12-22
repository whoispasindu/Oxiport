//! Builds the dictionaries, step for step like the original's `_DictSAXHandler`.

use std::borrow::Cow;

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyKeyError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::read::names::Names;
use crate::read::options::{Force, Maker, Options};
use crate::read::scanner::{Event, Scanner};

type Object<'py> = Bound<'py, PyAny>;

/// An element that is not finished, or what surrounds the document.
#[derive(Default)]
struct Level<'a, 'py> {
    item: Option<Object<'py>>,
    text: Cow<'a, str>,
}

/// Turns the pieces of a document into dictionaries.
pub struct Builder<'a, 'o, 'py> {
    py: Python<'py>,
    options: &'o Options<'py>,
    interrupted: &'o Object<'py>,
    names: Names<'py>,
    attribute_names: Names<'py>,
    /// The path that functions of the program get. It stays empty if there are none.
    path: Bound<'py, PyList>,
    depth: isize,
    outer: Vec<Level<'a, 'py>>,
    level: Level<'a, 'py>,
    is_separator_pending: bool,
}

impl<'a, 'o, 'py> Builder<'a, 'o, 'py> {
    /// Starts with nothing.
    pub fn new(py: Python<'py>, options: &'o Options<'py>, interrupted: &'o Object<'py>) -> Self {
        Self {
            py,
            options,
            interrupted,
            names: Names::new(),
            attribute_names: Names::new(),
            path: PyList::empty(py),
            depth: 0,
            outer: Vec::new(),
            level: Level::default(),
            is_separator_pending: false,
        }
    }

    /// The finished document.
    pub fn finish(self) -> Option<Object<'py>> {
        self.level.item
    }

    /// Adds the next piece.
    pub fn handle(&mut self, event: Event<'a>, scanner: &mut Scanner<'a>) -> PyResult<()> {
        match event {
            Event::Start(name) => self.start(&name, scanner),
            Event::End(name) => self.end(&name),
            Event::Text(text) => {
                self.text(text);
                Ok(())
            }
            Event::Comment(text) => self.comment(&text),
        }
    }

    fn depth(&self) -> isize {
        if self.options.shows_path {
            isize::try_from(self.path.len()).unwrap_or(isize::MAX)
        } else {
            self.depth
        }
    }

    fn start(&mut self, full_name: &str, scanner: &mut Scanner<'a>) -> PyResult<()> {
        self.is_separator_pending = true;
        let name = self.name(full_name)?;
        self.depth += 1;
        let shown = if self.options.shows_path {
            Some(self.extend_path(name, scanner)?)
        } else {
            None
        };
        if self.depth() >= self.options.item_depth {
            let item = match shown {
                Some(attributes) => self.processed(&attributes)?,
                None => self.attributes(scanner)?,
            };
            let level = Level {
                item,
                text: Cow::default(),
            };
            self.outer.push(std::mem::replace(&mut self.level, level));
        }
        Ok(())
    }

    fn attributes(&mut self, scanner: &mut Scanner<'a>) -> PyResult<Option<Object<'py>>> {
        let is_bare = scanner.attributes.is_empty() && scanner.declarations.is_empty();
        if is_bare || !self.options.xml_attribs {
            return Ok(None);
        }
        let item = self.dictionary()?;
        for (name, value) in &scanner.attributes {
            item.set_item(self.attribute_name(name)?, &**value)?;
        }
        if let Some(declared) = self.declared(scanner)? {
            item.set_item(self.attribute_name("xmlns")?, declared)?;
        }
        Ok(Some(item))
    }

    /// Adds an element to the path and returns its attributes as the path has them.
    fn extend_path(
        &mut self,
        name: Object<'py>,
        scanner: &mut Scanner<'a>,
    ) -> PyResult<Object<'py>> {
        let attributes = self.dictionary()?;
        for (name, value) in &scanner.attributes {
            attributes.set_item(&**name, &**value)?;
        }
        if let Some(declared) = self.declared(scanner)? {
            attributes.set_item("xmlns", declared)?;
        }
        let shown = attributes.is_truthy()?.then_some(&attributes);
        self.path.append((name, shown))?;
        Ok(attributes)
    }

    fn processed(&mut self, attributes: &Object<'py>) -> PyResult<Option<Object<'py>>> {
        if !self.options.xml_attribs {
            return Ok(None);
        }
        let entries = PyList::empty(self.py);
        for pair in attributes.call_method0("items")?.try_iter()? {
            let (name, value): (String, Object<'py>) = pair?.extract()?;
            let key = self.attribute_name(&name)?;
            let entry = match &self.options.postprocessor {
                Some(function) if function.is_truthy()? => {
                    function.call1((&self.path, key, value))?
                }
                _ => (key, value).into_bound_py_any(self.py)?,
            };
            if entry.is_truthy()? {
                entries.append(entry)?;
            }
        }
        let item = match &self.options.maker {
            Maker::Dict => self.py.get_type::<PyDict>().call1((entries,))?,
            Maker::Ordered(maker) => maker.call1((entries,))?,
        };
        Ok(item.is_truthy()?.then_some(item))
    }

    fn declared(&self, scanner: &mut Scanner<'a>) -> PyResult<Option<Object<'py>>> {
        if scanner.declarations.is_empty() {
            return Ok(None);
        }
        let declared = self.dictionary()?;
        for (prefix, uri) in scanner.declarations.drain(..) {
            declared.set_item(prefix, uri.as_deref())?;
        }
        Ok(Some(declared))
    }

    fn end(&mut self, full_name: &str) -> PyResult<()> {
        self.is_separator_pending = true;
        let name = self.name(full_name)?;
        let is_streamed = self.depth() == self.options.item_depth;
        if is_streamed || !self.outer.is_empty() {
            let outer = if is_streamed { None } else { self.outer.pop() };
            let level = std::mem::replace(&mut self.level, outer.unwrap_or_default());
            let item = self.finished(&name, level)?;
            if is_streamed {
                self.stream(item)?;
                self.level = self.outer.pop().unwrap_or_default();
            } else {
                let parent = self.level.item.take();
                self.level.item = self.push(parent, name, item)?;
            }
        } else {
            self.level = Level::default();
        }
        self.depth -= 1;
        if self.options.shows_path {
            self.path.call_method0("pop")?;
        }
        Ok(())
    }

    /// The value of an element: a dictionary, a text or `None`.
    fn finished(&mut self, name: &Object<'py>, level: Level<'a, 'py>) -> PyResult<Object<'py>> {
        let text = if self.options.strip_whitespace {
            level.text.trim()
        } else {
            &level.text
        };
        let mut item = level.item;
        if text.is_empty() {
            return Ok(item.unwrap_or_else(|| self.py.None().into_bound(self.py)));
        }
        let text = PyString::new(self.py, text).into_any();
        if self.is_forced(&self.options.force_cdata, name, &text)? && item.is_none() {
            item = Some(self.dictionary()?);
        }
        let Some(item) = item else {
            return Ok(text);
        };
        self.push(Some(item.clone()), self.options.cdata_key.clone(), text)?;
        Ok(item)
    }

    fn stream(&self, item: Object<'py>) -> PyResult<()> {
        let goes_on = match &self.options.item_callback {
            Some(callback) => callback.call1((&self.path, item))?.is_truthy()?,
            None => true,
        };
        if goes_on {
            Ok(())
        } else {
            helper(self.py, "stop")?.call1((self.interrupted,))?;
            Ok(())
        }
    }

    fn text(&mut self, text: Cow<'a, str>) {
        if self.depth() < self.options.item_depth {
            return;
        }
        if self.level.text.is_empty() {
            self.level.text = text;
        } else {
            let whole = self.level.text.to_mut();
            if self.is_separator_pending {
                whole.push_str(&self.options.cdata_separator);
            }
            whole.push_str(&text);
        }
        self.is_separator_pending = false;
    }

    fn comment(&mut self, text: &str) -> PyResult<()> {
        self.is_separator_pending = true;
        let text = if self.options.strip_whitespace {
            text.trim()
        } else {
            text
        };
        let key = self.options.comment_key.clone();
        if self.depth() < self.options.item_depth {
            if let Some(function) = &self.options.postprocessor {
                function.call1((&self.path, key, text))?;
            }
            return Ok(());
        }
        let text = PyString::new(self.py, text).into_any();
        let item = self.level.item.take();
        self.level.item = self.push(item, key, text)?;
        Ok(())
    }

    fn push(
        &self,
        item: Option<Object<'py>>,
        mut key: Object<'py>,
        mut data: Object<'py>,
    ) -> PyResult<Option<Object<'py>>> {
        if let Some(function) = &self.options.postprocessor {
            let result = function.call1((&self.path, key, data))?;
            if result.is_none() {
                return Ok(item);
            }
            (key, data) = unpack(result)?;
        }
        let item = match item {
            Some(item) => item,
            None => self.dictionary()?,
        };
        let known = match item.cast_exact::<PyDict>() {
            Ok(dict) => dict.get_item(&key)?,
            Err(_) if item.contains(&key)? => Some(item.get_item(&key)?),
            Err(_) => None,
        };
        match known {
            Some(value) => match value.cast::<PyList>() {
                Ok(list) if list.is_exact_instance_of::<PyList>() => list.append(data)?,
                Ok(list) => drop(list.call_method1("append", (data,))?),
                Err(_) => item.set_item(key, PyList::new(self.py, [value, data])?)?,
            },
            None if self.is_forced(&self.options.force_list, &key, &data)? => {
                item.set_item(key, PyList::new(self.py, [data])?)?;
            }
            None => item.set_item(key, data)?,
        }
        Ok(Some(item))
    }

    fn is_forced(
        &self,
        force: &Force<'py>,
        key: &Object<'py>,
        value: &Object<'py>,
    ) -> PyResult<bool> {
        match force {
            Force::Always => Ok(true),
            Force::Never => Ok(false),
            Force::Listed(names) if key.is_exact_instance_of::<PyString>() => names.contains(key),
            Force::Listed(chooser) | Force::Ask(chooser) => helper(self.py, "choose")?
                .call1((chooser, &self.path, key, value))?
                .is_truthy(),
        }
    }

    fn dictionary(&self) -> PyResult<Object<'py>> {
        match &self.options.maker {
            Maker::Dict => Ok(PyDict::new(self.py).into_any()),
            Maker::Ordered(maker) => maker.call0(),
        }
    }

    fn name(&mut self, full_name: &str) -> PyResult<Object<'py>> {
        let (py, options) = (self.py, self.options);
        let make = || short_name(py, options, full_name);
        if options.runs_program && options.namespaces.is_some() {
            make()
        } else {
            self.names.get(full_name, make)
        }
    }

    fn attribute_name(&mut self, full_name: &str) -> PyResult<Object<'py>> {
        let (py, options) = (self.py, self.options);
        let make = || {
            let name = short_name(py, options, full_name)?;
            let name = name.cast::<PyString>()?.to_cow()?;
            Ok(PyString::new(py, &format!("{}{name}", options.attr_prefix)).into_any())
        };
        if options.runs_program && options.namespaces.is_some() {
            make()
        } else {
            self.attribute_names.get(full_name, make)
        }
    }
}

/// Puts the program's short form of the namespace in front of a name.
fn short_name<'py>(
    py: Python<'py>,
    options: &Options<'py>,
    full_name: &str,
) -> PyResult<Object<'py>> {
    let unchanged = || Ok(PyString::new(py, full_name).into_any());
    let Some(namespaces) = &options.namespaces else {
        return unchanged();
    };
    let Some((namespace, name)) = full_name.rsplit_once(options.separator) else {
        return unchanged();
    };
    let short = match namespaces.get_item(namespace) {
        Err(error) if error.is_instance_of::<PyKeyError>(py) => {
            PyString::new(py, namespace).into_any()
        }
        short => short?,
    };
    if !short.is_truthy()? {
        return Ok(PyString::new(py, name).into_any());
    }
    let separator = PyString::new(py, options.separator.encode_utf8(&mut [0; 4]));
    separator.call_method1("join", ((short, name),))
}

/// Does what `key, data = result` does.
fn unpack(result: Object<'_>) -> PyResult<(Object<'_>, Object<'_>)> {
    if let Ok(pair) = result.cast_exact::<PyTuple>()
        && pair.len() == 2
    {
        return Ok((pair.get_item(0)?, pair.get_item(1)?));
    }
    helper(result.py(), "unpack_pair")?
        .call1((result,))?
        .extract()
}

/// A function that does something the way Python code does it, with the same exceptions and their contexts.
fn helper<'py>(py: Python<'py>, name: &str) -> PyResult<Object<'py>> {
    py.import(intern!(py, "oxiport_xmltodict._helpers"))?
        .getattr(name)
}
