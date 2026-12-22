//! Writes elements, step for step like the original's `_emit`.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::stop::{Outcome, Stop};
use crate::write::options::Options;
use crate::write::scalar;
use crate::write::text::{Place, check_name, write};

const DEEPEST: usize = 150;
const ELEMENTS_BETWEEN_PAUSES: usize = 1 << 14;

/// A document that is being written.
pub struct Document<'py> {
    options: Options<'py>,
    output: String,
    longest: usize,
    elements: usize,
}

/// What an element has inside.
#[derive(Default)]
struct Inside<'py> {
    children: Vec<(Bound<'py, PyString>, Bound<'py, PyAny>)>,
    text: Option<Bound<'py, PyAny>>,
}

impl<'py> Document<'py> {
    /// Starts with an empty document. One that gets longer than `longest` is left to Python.
    pub fn new(options: Options<'py>, longest: usize) -> Self {
        Self {
            options,
            output: String::new(),
            longest,
            elements: 0,
        }
    }

    /// Writes the whole dictionary.
    pub fn write(mut self, input: &Bound<'py, PyAny>) -> Outcome<String> {
        if !self.options.is_mapping(input) {
            return Err(Stop::LeaveToPython);
        }
        let is_full = self.options.full_document;
        if is_full {
            let encoding = &self.options.encoding;
            self.output = format!("<?xml version=\"1.0\" encoding=\"{encoding}\"?>\n");
        }
        let mut has_root = false;
        for (key, value) in entries(input)? {
            let is_comment = scalar::exact(&key)? == self.options.comment_key;
            if is_full && has_root && !is_comment {
                return Err(Stop::LeaveToPython);
            }
            self.entry(&key, &value, 0)?;
            has_root |= !is_comment;
        }
        if is_full && !has_root {
            return Err(Stop::LeaveToPython);
        }
        Ok(self.output)
    }

    fn entry(
        &mut self,
        key: &Bound<'py, PyString>,
        value: &Bound<'py, PyAny>,
        depth: usize,
    ) -> Outcome<()> {
        let name = scalar::exact(key)?;
        if name == self.options.comment_key {
            return self.comments(value, depth);
        }
        check_name(&name)?;
        if depth > DEEPEST {
            return Err(Stop::LeaveToPython);
        }
        if let Ok(values) = value.cast_exact::<PyList>() {
            self.elements(&name, values.iter(), depth)
        } else if let Ok(values) = value.cast_exact::<PyTuple>() {
            self.elements(&name, values.iter(), depth)
        } else {
            self.element(&name, value, depth)
        }
    }

    fn elements(
        &mut self,
        name: &str,
        values: impl Iterator<Item = Bound<'py, PyAny>>,
        depth: usize,
    ) -> Outcome<()> {
        for (index, value) in values.enumerate() {
            if self.options.full_document && depth == 0 && index > 0 {
                return Err(Stop::LeaveToPython);
            }
            self.element(name, &value, depth)?;
        }
        Ok(())
    }

    fn element(&mut self, name: &str, value: &Bound<'py, PyAny>, depth: usize) -> Outcome<()> {
        self.pause(value.py())?;
        self.indent(depth);
        self.output.push('<');
        self.output.push_str(name);
        let inside = if value.is_none() {
            Inside::default()
        } else if self.options.is_mapping(value) {
            self.attributes(value)?
        } else {
            Inside {
                children: Vec::new(),
                text: Some(value.clone()),
            }
        };
        let is_nested = self.options.pretty && !inside.children.is_empty();
        let tag_end = self.output.len();
        self.output.push('>');
        if is_nested {
            self.output.push_str(&self.options.newl);
        }
        for (key, child) in &inside.children {
            self.entry(key, child, depth + 1)?;
        }
        if let Some(text) = &inside.text {
            write(
                &mut self.output,
                &scalar::text(text, &self.options)?,
                Place::Element,
            )?;
        }
        if is_nested {
            self.indent(depth);
        }
        if self.options.short_empty_elements && self.output.len() == tag_end + 1 {
            self.output.truncate(tag_end);
            self.output.push_str("/>");
        } else {
            self.output.push_str("</");
            self.output.push_str(name);
            self.output.push('>');
        }
        if self.options.pretty && depth > 0 {
            self.output.push_str(&self.options.newl);
        }
        Ok(())
    }

    /// Checks the length, and lets signals and other threads have their turn now and then.
    fn pause(&mut self, py: Python<'py>) -> Outcome<()> {
        if self.output.len() > self.longest {
            return Err(Stop::LeaveToPython);
        }
        self.elements += 1;
        if self.elements.is_multiple_of(ELEMENTS_BETWEEN_PAUSES) {
            py.check_signals()?;
            py.detach(|| ());
        }
        Ok(())
    }

    /// Writes the attributes among the entries and returns the rest.
    fn attributes(&mut self, value: &Bound<'py, PyAny>) -> Outcome<Inside<'py>> {
        let mut inside = Inside::default();
        let mut names_namespaces = false;
        let mut declares = false;
        for (key, value) in entries(value)? {
            let name = scalar::exact(&key)?;
            if name == self.options.cdata_key {
                inside.text = self.element_text(value);
                continue;
            }
            let Some(name) = name.strip_prefix(&self.options.attr_prefix) else {
                if !value.cast::<PyList>().is_ok_and(|list| list.is_empty()) {
                    inside.children.push((key, value));
                }
                continue;
            };
            if name == "xmlns" && self.options.is_mapping(&value) {
                declares = true;
                self.declarations(&value)?;
                continue;
            }
            names_namespaces |= name.starts_with("xmlns");
            self.attribute(name, &value)?;
        }
        if declares && names_namespaces {
            return Err(Stop::LeaveToPython);
        }
        Ok(inside)
    }

    fn element_text(&self, value: Bound<'py, PyAny>) -> Option<Bound<'py, PyAny>> {
        if value.is_none() {
            return None;
        }
        match value.cast_exact::<PyList>().map(|list| list.get_item(0)) {
            Ok(Ok(only))
                if value.len().is_ok_and(|length| length == 1)
                    && only.is_exact_instance_of::<PyString>() =>
            {
                Some(only)
            }
            _ => Some(value),
        }
    }

    fn declarations(&mut self, namespaces: &Bound<'py, PyAny>) -> Outcome<()> {
        for (prefix, uri) in entries(namespaces)? {
            let prefix = scalar::exact(&prefix)?;
            let name = if prefix.is_empty() {
                Cow::Borrowed("xmlns")
            } else {
                Cow::Owned(format!("xmlns:{prefix}"))
            };
            check_name(&prefix)?;
            self.attribute(&name, &uri)?;
        }
        Ok(())
    }

    fn attribute(&mut self, name: &str, value: &Bound<'py, PyAny>) -> Outcome<()> {
        check_name(name)?;
        self.output.push(' ');
        self.output.push_str(name);
        self.output.push('=');
        let value = if value.is_none() {
            Cow::Borrowed("")
        } else {
            scalar::text(value, &self.options)?
        };
        write(&mut self.output, &value, Place::Attribute)
    }

    fn comments(&mut self, value: &Bound<'py, PyAny>, depth: usize) -> Outcome<()> {
        let Ok(comments) = value.cast_exact::<PyList>() else {
            return self.comment(value, depth);
        };
        comments
            .iter()
            .try_for_each(|comment| self.comment(&comment, depth))
    }

    fn comment(&mut self, value: &Bound<'py, PyAny>, depth: usize) -> Outcome<()> {
        if value.is_none() {
            return Ok(());
        }
        let text = scalar::text(value, &self.options)?;
        if text.is_empty() {
            return Ok(());
        }
        if text.contains("--") || text.ends_with('-') {
            return Err(Stop::LeaveToPython);
        }
        self.indent(depth);
        self.output.push_str("<!--");
        write(&mut self.output, &text, Place::Comment)?;
        self.output.push_str("-->");
        if self.options.pretty {
            self.output.push_str(&self.options.newl);
        }
        Ok(())
    }

    fn indent(&mut self, depth: usize) {
        if self.options.pretty {
            for _ in 0..depth {
                self.output.push_str(&self.options.indent);
            }
        }
    }
}

/// The entries of a dictionary whose keys are plain strings.
fn entries<'py>(
    value: &Bound<'py, PyAny>,
) -> Outcome<Vec<(Bound<'py, PyString>, Bound<'py, PyAny>)>> {
    let mut entries = Vec::with_capacity(value.len()?);
    let mut add = |key: Bound<'py, PyAny>, value| match key.cast_into_exact::<PyString>() {
        Ok(key) => {
            entries.push((key, value));
            Ok(())
        }
        Err(_) => Err(Stop::LeaveToPython),
    };
    if let Ok(dict) = value.cast_exact::<PyDict>() {
        dict.iter().try_for_each(|(key, value)| add(key, value))?;
    } else {
        for entry in value.call_method0("items")?.try_iter()? {
            let (key, value) = entry?.extract()?;
            add(key, value)?;
        }
    }
    Ok(entries)
}
