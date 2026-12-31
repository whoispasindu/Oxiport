//! Iterative ElementTree construction and writing parser state back to Python.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyString, PyTuple};

use crate::names::Namespace;
use crate::parser::{ParseResult, RecordedError};
use crate::stop::{Found, Stop, Watch};
use crate::tag::OwnedDetail;
use crate::tree::{NodeId, NodeKind, Tree};

/// Iteratively ensures ElementTree elements exist for all nodes reachable from `roots`.
pub fn ensure_elements(
    py: Python<'_>,
    tree: &Tree,
    roots: &[NodeId],
    elements: &mut Vec<Option<Py<PyAny>>>,
    et: (&Bound<'_, PyAny>, &Bound<'_, PyAny>),
    follow_parents: bool,
) -> Found<Vec<NodeId>> {
    if elements.len() < tree.nodes.len() {
        elements.resize_with(tree.nodes.len(), || None);
    }
    let mut visited = vec![false; tree.nodes.len()];
    let mut stack: Vec<NodeId> = roots.to_vec();
    let mut to_build = Vec::new();
    let mut all_reachable = Vec::new();
    let mut watch = Watch::default();
    while let Some(id) = stack.pop() {
        watch.step()?;
        let Some(slot) = visited.get_mut(id.0) else {
            return Err(Stop::NotMine);
        };
        if *slot {
            continue;
        }
        *slot = true;
        all_reachable.push(id);
        if elements.get(id.0).is_some_and(Option::is_none) {
            to_build.push(id);
        }
        let node = tree.node(id)?;
        for &child in node.children.iter().rev() {
            stack.push(child);
        }
        for &child in node.child_nodes.iter().rev() {
            stack.push(child);
        }
        if follow_parents && let Some(parent) = node.parent {
            stack.push(parent);
        }
    }
    if to_build.is_empty() {
        return Ok(all_reachable);
    }
    build_node_elements(py, tree, &to_build, elements, et, &mut watch)?;
    attach_children(py, tree, &to_build, elements, &mut watch)?;
    Ok(all_reachable)
}

fn build_node_elements(
    py: Python<'_>,
    tree: &Tree,
    ids: &[NodeId],
    elements: &mut [Option<Py<PyAny>>],
    (et_element, et_comment): (&Bound<'_, PyAny>, &Bound<'_, PyAny>),
    watch: &mut Watch,
) -> Found<()> {
    let mut tag_cache: HashMap<(Namespace, &str), Bound<'_, PyString>> = HashMap::new();
    let mut attr_cache: HashMap<&str, Bound<'_, PyString>> = HashMap::new();
    let text_attr = pyo3::intern!(py, "text");
    let tail_attr = pyo3::intern!(py, "tail");
    for &id in ids {
        watch.step()?;
        let node = tree.node(id)?;
        let el = match node.kind {
            NodeKind::Document => et_element.call1((pyo3::intern!(py, "DOCUMENT_ROOT"),))?,
            NodeKind::DocumentFragment => {
                et_element.call1((pyo3::intern!(py, "DOCUMENT_FRAGMENT"),))?
            }
            NodeKind::Comment => {
                let data = node.text.as_deref().unwrap_or("");
                et_comment.call1((data,))?
            }
            NodeKind::Doctype => {
                let tag = pyo3::intern!(py, "<!DOCTYPE>");
                make_et_with_attrs(py, et_element, tag, &node.attributes, &mut attr_cache)?
            }
            NodeKind::Element => {
                let tag = cached_tag(py, node.namespace, &node.name, &mut tag_cache);
                make_et_with_attrs(py, et_element, &tag, &node.attributes, &mut attr_cache)?
            }
        };
        if node.kind != NodeKind::Comment
            && let Some(text) = node.text.as_deref()
        {
            el.setattr(text_attr, text)?;
        }
        if let Some(tail) = node.tail.as_deref() {
            el.setattr(tail_attr, tail)?;
        }
        if let Some(slot) = elements.get_mut(id.0) {
            *slot = Some(el.unbind());
        }
    }
    Ok(())
}

fn cached_tag<'py, 'a>(
    py: Python<'py>,
    ns: Namespace,
    name: &'a str,
    cache: &mut HashMap<(Namespace, &'a str), Bound<'py, PyString>>,
) -> Bound<'py, PyString> {
    if let Some(cached) = cache.get(&(ns, name)) {
        return cached.clone();
    }
    let tag = match ns.uri() {
        None => PyString::new(py, name),
        Some(uri) => PyString::new(py, &format!("{{{uri}}}{name}")),
    };
    cache.insert((ns, name), tag.clone());
    tag
}

fn make_et_with_attrs<'py, 'a>(
    py: Python<'py>,
    et_element: &Bound<'py, PyAny>,
    tag: &Bound<'py, PyString>,
    attrs: &'a [(String, String)],
    attr_cache: &mut HashMap<&'a str, Bound<'py, PyString>>,
) -> PyResult<Bound<'py, PyAny>> {
    if attrs.is_empty() {
        return et_element.call1((tag,));
    }
    let dict = PyDict::new(py);
    for (k, v) in attrs {
        let key = if let Some(cached) = attr_cache.get(k.as_str()) {
            cached.clone()
        } else {
            let s = PyString::new(py, k);
            attr_cache.insert(k.as_str(), s.clone());
            s
        };
        dict.set_item(key, v.as_str())?;
    }
    et_element.call1((tag, dict))
}

fn attach_children(
    py: Python<'_>,
    tree: &Tree,
    ids: &[NodeId],
    elements: &[Option<Py<PyAny>>],
    watch: &mut Watch,
) -> Found<()> {
    let append_name = pyo3::intern!(py, "append");
    let extend_name = pyo3::intern!(py, "extend");
    for &id in ids {
        watch.step()?;
        let node = tree.node(id)?;
        if node.children.is_empty() {
            continue;
        }
        let parent_el = elements
            .get(id.0)
            .and_then(Option::as_ref)
            .ok_or(Stop::NotMine)?
            .bind(py);
        if node.children.len() == 1 {
            let child_id = *node.children.first().ok_or(Stop::NotMine)?;
            let child_el = elements
                .get(child_id.0)
                .and_then(Option::as_ref)
                .ok_or(Stop::NotMine)?
                .bind(py);
            parent_el.call_method1(append_name, (child_el,))?;
        } else {
            let list = PyList::empty(py);
            for &child_id in &node.children {
                let child_el = elements
                    .get(child_id.0)
                    .and_then(Option::as_ref)
                    .ok_or(Stop::NotMine)?
                    .bind(py);
                list.append(child_el)?;
            }
            parent_el.call_method1(extend_name, (list,))?;
        }
    }
    Ok(())
}

/// Builds the Python error list entries for `parser.errors`.
pub fn fill_errors(
    py: Python<'_>,
    errors_list: &Bound<'_, PyList>,
    recorded: &[RecordedError],
) -> PyResult<()> {
    for err in recorded {
        let datavars = PyDict::new(py);
        match &err.detail {
            OwnedDetail::None => {}
            OwnedDetail::Name(s) => {
                datavars.set_item(pyo3::intern!(py, "name"), s.as_str())?;
            }
            OwnedDetail::Data(s) => {
                datavars.set_item(pyo3::intern!(py, "data"), s.as_str())?;
            }
            OwnedDetail::CharAsInt(n) => {
                datavars.set_item(pyo3::intern!(py, "charAsInt"), *n)?;
            }
            OwnedDetail::Pairs(pairs) => {
                for (k, v) in pairs {
                    datavars.set_item(PyString::intern(py, k), v.as_str())?;
                }
            }
        }
        let pos = PyTuple::new(py, [err.pos.0, err.pos.1])?;
        let code = PyString::intern(py, err.code);
        let item = PyTuple::new(py, [pos.into_any(), code.into_any(), datavars.into_any()])?;
        errors_list.append(item)?;
    }
    Ok(())
}

/// Writes the completed parse state onto the Python `HTMLParser` and its phases.
pub fn write_parser_state(
    py: Python<'_>,
    parser_obj: &Bound<'_, PyAny>,
    phases_dict: &Bound<'_, PyDict>,
    errors_list: &Bound<'_, PyList>,
    result: &ParseResult,
    initial_drop_newline: bool,
) -> PyResult<()> {
    fill_errors(py, errors_list, &result.errors)?;
    parser_obj.setattr(
        pyo3::intern!(py, "compatMode"),
        PyString::intern(py, result.compat_mode.as_str()),
    )?;
    parser_obj.setattr(
        pyo3::intern!(py, "framesetOK"),
        PyBool::new(py, result.frameset_ok),
    )?;
    parser_obj.setattr(
        pyo3::intern!(py, "firstStartTag"),
        PyBool::new(py, result.first_start_tag),
    )?;
    if let Some(phase_obj) = phases_dict.get_item(PyString::intern(py, result.phase.name()))? {
        parser_obj.setattr(pyo3::intern!(py, "phase"), phase_obj)?;
    }
    if let Some(orig) = result.original_phase
        && let Some(orig_obj) = phases_dict.get_item(PyString::intern(py, orig.name()))?
    {
        parser_obj.setattr(pyo3::intern!(py, "originalPhase"), orig_obj)?;
    }
    if result.drop_newline != initial_drop_newline
        && let Some(in_body) = phases_dict.get_item(pyo3::intern!(py, "inBody"))?
    {
        let attr = if result.drop_newline {
            pyo3::intern!(py, "processSpaceCharactersDropNewline")
        } else {
            pyo3::intern!(py, "processSpaceCharactersNonPre")
        };
        let method = in_body.getattr(attr)?;
        in_body.setattr(pyo3::intern!(py, "processSpaceCharacters"), method)?;
    }
    if let Some(tt_orig) = result.table_text_original_phase
        && let Some(in_tt) = phases_dict.get_item(pyo3::intern!(py, "inTableText"))?
        && let Some(orig_obj) = phases_dict.get_item(PyString::intern(py, tt_orig.name()))?
    {
        in_tt.setattr(pyo3::intern!(py, "originalPhase"), orig_obj)?;
    }
    Ok(())
}
