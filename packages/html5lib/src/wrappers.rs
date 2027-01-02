//! The builder's wrapper objects, made when somebody asks for them.

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::later::{LaterState, get_element};
use crate::output::ensure_elements;
use crate::stop::Watch;
use crate::tree::{NodeId, NodeKind, Tree};

/// Gives `builder` the state it has after a parse in Python.
pub fn fill_state(
    py: Python<'_>,
    mut state: LaterState,
    builder: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let mut roots = vec![state.tree.document];
    roots.extend_from_slice(&state.tree.open_elements);
    roots.extend(state.tree.active_formatting.iter().flatten().copied());
    if let Some(h) = state.tree.head_pointer {
        roots.push(h);
    }
    if let Some(f) = state.tree.form_pointer {
        roots.push(f);
    }
    let et = (
        state.classes.et_element.bind(py),
        state.classes.et_comment.bind(py),
    );
    let reachable = ensure_elements(py, &state.tree, &roots, &mut state.elements, et, true)
        .map_err(|_| PyRuntimeError::new_err("element build failed"))?;
    let wrappers = build_wrappers(py, &state, &reachable)?;
    assign_builder_attrs(py, &state, &wrappers, builder)
}

fn build_wrappers(
    py: Python<'_>,
    state: &LaterState,
    reachable: &[NodeId],
) -> PyResult<Vec<Option<Py<PyAny>>>> {
    let mut wrappers: Vec<Option<Py<PyAny>>> = Vec::new();
    wrappers.resize_with(state.tree.nodes.len(), || None);
    let mut watch = Watch::default();
    let allocate = state.classes.allocate.bind(py);
    for &id in reachable {
        watch.step()?;
        let obj = make_wrapper(py, state, id, allocate)?;
        if let Some(slot) = wrappers.get_mut(id.0) {
            *slot = Some(obj);
        }
    }
    link_wrappers(py, &state.tree, reachable, &wrappers, &mut watch)?;
    Ok(wrappers)
}

fn make_wrapper(
    py: Python<'_>,
    state: &LaterState,
    id: NodeId,
    allocate: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let node = state
        .tree
        .node(id)
        .map_err(|_| PyRuntimeError::new_err("invalid node"))?;
    let el = get_element(py, &state.elements, id)?;
    let cls = match node.kind {
        NodeKind::Document => state.classes.document_class.bind(py),
        NodeKind::Doctype => state.classes.doctype_class.bind(py),
        NodeKind::Comment => state.classes.comment_class.bind(py),
        NodeKind::Element => state.classes.element_class.bind(py),
        NodeKind::DocumentFragment => state.classes.fragment_class.bind(py),
    };
    let obj = allocate.call1((cls,))?;
    let dict_any = obj.getattr(pyo3::intern!(py, "__dict__"))?;
    let dict = dict_any.cast::<PyDict>()?;
    if node.kind != NodeKind::Comment {
        let py_name = PyString::new(py, &node.name);
        let py_ns = match node.namespace.uri() {
            None => py.None(),
            Some(uri) => PyString::intern(py, uri).into_any().unbind(),
        };
        let ns_tuple = PyTuple::new(
            py,
            [
                PyString::intern(py, node.namespace.effective_uri()).into_any(),
                py_name.clone().into_any(),
            ],
        )?;
        dict.set_item(pyo3::intern!(py, "_name"), py_name)?;
        dict.set_item(pyo3::intern!(py, "_namespace"), py_ns)?;
        dict.set_item(pyo3::intern!(py, "_element"), el)?;
        dict.set_item(pyo3::intern!(py, "nameTuple"), ns_tuple)?;
    } else {
        dict.set_item(pyo3::intern!(py, "_element"), el)?;
    }
    dict.set_item(pyo3::intern!(py, "parent"), py.None())?;
    dict.set_item(pyo3::intern!(py, "_childNodes"), PyList::empty(py))?;
    dict.set_item(pyo3::intern!(py, "_flags"), PyList::empty(py))?;
    Ok(obj.unbind())
}

fn link_wrappers(
    py: Python<'_>,
    tree: &Tree,
    reachable: &[NodeId],
    wrappers: &[Option<Py<PyAny>>],
    watch: &mut Watch,
) -> PyResult<()> {
    let dict_name = pyo3::intern!(py, "__dict__");
    let parent_key = pyo3::intern!(py, "parent");
    let children_key = pyo3::intern!(py, "_childNodes");
    for &id in reachable {
        watch.step()?;
        let node = tree
            .node(id)
            .map_err(|_| PyRuntimeError::new_err("invalid node"))?;
        let Some(wrapper) = wrappers.get(id.0).and_then(Option::as_ref) else {
            continue;
        };
        let dict_any = wrapper.bind(py).getattr(dict_name)?;
        let dict = dict_any.cast::<PyDict>()?;
        if let Some(pid) = node.parent
            && let Some(pw) = wrappers.get(pid.0).and_then(Option::as_ref)
        {
            dict.set_item(parent_key, pw.bind(py))?;
        }
        if !node.child_nodes.is_empty() {
            let list = PyList::empty(py);
            for &cid in &node.child_nodes {
                if let Some(cw) = wrappers.get(cid.0).and_then(Option::as_ref) {
                    list.append(cw.bind(py))?;
                }
            }
            dict.set_item(children_key, list)?;
        }
    }
    Ok(())
}

fn assign_builder_attrs(
    py: Python<'_>,
    state: &LaterState,
    wrappers: &[Option<Py<PyAny>>],
    builder: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let dict_any = builder.getattr(pyo3::intern!(py, "__dict__"))?;
    let dict = dict_any.cast::<PyDict>()?;
    let doc_key = pyo3::intern!(py, "document");
    if !dict.contains(doc_key)?
        && let Some(doc_w) = wrappers.get(state.tree.document.0).and_then(Option::as_ref)
    {
        dict.set_item(doc_key, doc_w.bind(py))?;
    }
    let open_key = pyo3::intern!(py, "openElements");
    if !dict.contains(open_key)? {
        let open_list = PyList::empty(py);
        for &id in &state.tree.open_elements {
            if let Some(w) = wrappers.get(id.0).and_then(Option::as_ref) {
                open_list.append(w.bind(py))?;
            }
        }
        dict.set_item(open_key, open_list)?;
    }
    let afe_key = pyo3::intern!(py, "activeFormattingElements");
    if !dict.contains(afe_key)? {
        let afe_items = PyList::empty(py);
        for entry in &state.tree.active_formatting {
            match entry {
                None => afe_items.append(py.None())?,
                Some(id) => {
                    if let Some(w) = wrappers.get(id.0).and_then(Option::as_ref) {
                        afe_items.append(w.bind(py))?;
                    }
                }
            }
        }
        dict.set_item(
            afe_key,
            state.classes.afe_class.bind(py).call1((afe_items,))?,
        )?;
    }
    set_optional_pointer(
        py,
        dict,
        pyo3::intern!(py, "headPointer"),
        state.tree.head_pointer,
        wrappers,
    )?;
    set_optional_pointer(
        py,
        dict,
        pyo3::intern!(py, "formPointer"),
        state.tree.form_pointer,
        wrappers,
    )
}

fn set_optional_pointer(
    py: Python<'_>,
    dict: &Bound<'_, PyDict>,
    key: &Bound<'_, PyString>,
    target: Option<NodeId>,
    wrappers: &[Option<Py<PyAny>>],
) -> PyResult<()> {
    if !dict.contains(key)? {
        let val = target
            .and_then(|id| wrappers.get(id.0).and_then(Option::as_ref))
            .map_or_else(|| py.None(), |w| w.clone_ref(py));
        dict.set_item(key, val)?;
    }
    Ok(())
}
