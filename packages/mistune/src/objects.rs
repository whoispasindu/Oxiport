//! Tokens as Python objects.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::token::{Attrs, Body, Kind, Link, NAMES, Target, Token};

/// Tokens as a list of dictionaries.
pub fn list<'py>(py: Python<'py>, tokens: &[Token]) -> PyResult<Bound<'py, PyList>> {
    let list = PyList::empty(py);
    for token in tokens {
        list.append(dictionary(py, token)?)?;
    }
    Ok(list)
}

/// A token as a dictionary, with its keys in the order of the original.
pub fn dictionary<'py>(py: Python<'py>, token: &Token) -> PyResult<Bound<'py, PyDict>> {
    let made = PyDict::new(py);
    let name = NAMES.get(token.kind as usize).unwrap_or(&"");
    made.set_item(intern!(py, "type"), PyString::intern(py, name))?;
    let is_late = is_late(token);
    match &token.body {
        Body::Raw(raw) => made.set_item(intern!(py, "raw"), raw)?,
        Body::Text(text) => made.set_item(intern!(py, "text"), text)?,
        Body::Children(children) if !is_late => {
            made.set_item(intern!(py, "children"), list(py, children)?)?;
        }
        _ => {}
    }
    match &token.attrs {
        Attrs::Newlines(count) => made.set_item(intern!(py, "newlines"), count)?,
        Attrs::Heading { is_setext, .. } => heading(token, *is_setext, &made)?,
        Attrs::Code { fence, .. } => {
            let style = if fence.is_some() { "fenced" } else { "indent" };
            made.set_item(intern!(py, "style"), PyString::intern(py, style))?;
            if let Some((marker, length)) = fence {
                let marker = String::from_iter(std::iter::repeat_n(*marker, *length));
                made.set_item(intern!(py, "marker"), marker)?;
            }
            add_attributes(token, &made)?;
        }
        Attrs::List(list) => {
            made.set_item(intern!(py, "tight"), list.is_tight)?;
            made.set_item(intern!(py, "bullet"), list.bullet)?;
            add_attributes(token, &made)?;
        }
        Attrs::Link(link) => {
            add_attributes(token, &made)?;
            if let Some((key, label)) = &link.label {
                made.set_item(intern!(py, "ref"), key)?;
                made.set_item(intern!(py, "label"), label)?;
            }
        }
        _ => add_attributes(token, &made)?,
    }
    if let Body::Children(children) = &token.body
        && is_late
    {
        made.set_item(intern!(py, "children"), list(py, children)?)?;
    }
    Ok(made)
}

/// Whether a token got its children after everything else.
fn is_late(token: &Token) -> bool {
    matches!(token.kind, Kind::Heading | Kind::TableCell)
}

fn heading(token: &Token, is_setext: bool, made: &Bound<'_, PyDict>) -> PyResult<()> {
    let py = made.py();
    let style = intern!(py, "style");
    if is_setext {
        made.set_item(style, intern!(py, "setext"))?;
        return add_attributes(token, made);
    }
    add_attributes(token, made)?;
    made.set_item(style, intern!(py, "atx"))
}

fn add_attributes(token: &Token, made: &Bound<'_, PyDict>) -> PyResult<()> {
    match attributes(made.py(), token)? {
        Some(attrs) => made.set_item(intern!(made.py(), "attrs"), attrs),
        None => Ok(()),
    }
}

/// `attrs` of a token, if it has some.
pub fn attributes<'py>(py: Python<'py>, token: &Token) -> PyResult<Option<Bound<'py, PyDict>>> {
    let attrs = PyDict::new(py);
    match &token.attrs {
        Attrs::None | Attrs::Newlines(_) | Attrs::Code { info: None, .. } => return Ok(None),
        Attrs::Code {
            info: Some(info), ..
        } => attrs.set_item(intern!(py, "info"), info)?,
        Attrs::Heading { level, id, .. } => {
            attrs.set_item(intern!(py, "level"), level)?;
            if let Some(id) = id {
                attrs.set_item(intern!(py, "id"), id)?;
            }
        }
        Attrs::List(list) => {
            attrs.set_item(intern!(py, "depth"), list.depth)?;
            attrs.set_item(intern!(py, "ordered"), list.is_ordered)?;
            if let Some(start) = list.start {
                attrs.set_item(intern!(py, "start"), start)?;
            }
        }
        Attrs::Link(link) => link_attributes(link, &attrs)?,
        Attrs::Cell { align, is_head } => {
            attrs.set_item(intern!(py, "align"), align.map(|align| align.name()))?;
            attrs.set_item(intern!(py, "head"), is_head)?;
        }
        Attrs::Index(index) => attrs.set_item(intern!(py, "index"), index)?,
        Attrs::Note { key, index } => {
            attrs.set_item(intern!(py, "key"), key)?;
            attrs.set_item(intern!(py, "index"), index)?;
        }
        Attrs::Checked(is_checked) => attrs.set_item(intern!(py, "checked"), is_checked)?,
        Attrs::Title(title) => attrs.set_item(intern!(py, "title"), title.object(py))?,
        Attrs::Ruby(ruby) => attrs.set_item(intern!(py, "rt"), ruby)?,
    }
    Ok(Some(attrs))
}

fn link_attributes(link: &Link, attrs: &Bound<'_, PyDict>) -> PyResult<()> {
    let py = attrs.py();
    let (name, title_name) = (intern!(py, "url"), intern!(py, "title"));
    match &link.target {
        Target::Direct { url, title } => {
            attrs.set_item(name, url)?;
            match title {
                Some(title) => attrs.set_item(title_name, title),
                None => Ok(()),
            }
        }
        Target::Reference(reference) => {
            attrs.set_item(name, reference.url.object(py))?;
            let title = reference.title.as_ref().map(|title| title.object(py));
            attrs.set_item(title_name, title)
        }
    }
}
