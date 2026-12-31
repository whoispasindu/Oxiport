//! Lazy wrapper materialization for `TreeBuilder` attributes.

use std::sync::Mutex;

use pyo3::exceptions::PyRuntimeError;
use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyList, PySlice};

use crate::tree::{Node, NodeId, Tree};
use crate::wrappers::fill_state;

/// Python wrapper classes belonging to one `etree.TreeBuilder` class.
#[derive(Debug)]
pub struct TreeClasses {
    pub document_class: Py<PyAny>,
    pub doctype_class: Py<PyAny>,
    pub element_class: Py<PyAny>,
    pub comment_class: Py<PyAny>,
    pub fragment_class: Py<PyAny>,
    pub afe_class: Py<PyAny>,
    pub et_element: Py<PyAny>,
    pub et_comment: Py<PyAny>,
    pub allocate: Py<PyAny>,
}

impl TreeClasses {
    /// Clones all Python class references.
    pub fn clone_ref(&self, py: Python<'_>) -> Self {
        Self {
            document_class: self.document_class.clone_ref(py),
            doctype_class: self.doctype_class.clone_ref(py),
            element_class: self.element_class.clone_ref(py),
            comment_class: self.comment_class.clone_ref(py),
            fragment_class: self.fragment_class.clone_ref(py),
            afe_class: self.afe_class.clone_ref(py),
            et_element: self.et_element.clone_ref(py),
            et_comment: self.et_comment.clone_ref(py),
            allocate: self.allocate.clone_ref(py),
        }
    }

    /// Visits all held Python references for GC traversal.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let refs = [
            &self.document_class,
            &self.doctype_class,
            &self.element_class,
            &self.comment_class,
            &self.fragment_class,
            &self.afe_class,
            &self.et_element,
            &self.et_comment,
            &self.allocate,
        ];
        refs.into_iter().try_for_each(|obj| visit.call(obj))
    }
}

#[derive(Debug)]
/// The finished tree with the elements that belong to its nodes.
pub(crate) struct LaterState {
    pub(crate) tree: Tree,
    pub(crate) elements: Vec<Option<Py<PyAny>>>,
    pub(crate) classes: TreeClasses,
}

/// Holds the finished arena and ElementTree elements until wrapper objects are requested.
#[pyclass(module = "oxiport_html5lib._core")]
#[derive(Debug)]
pub struct Later(Mutex<Option<LaterState>>);

impl Later {
    /// Creates a new lazy wrapper holder.
    pub fn new(tree: Tree, elements: Vec<Option<Py<PyAny>>>, classes: TreeClasses) -> Self {
        Self(Mutex::new(Some(LaterState {
            tree,
            elements,
            classes,
        })))
    }

    fn take(&self) -> PyResult<Option<LaterState>> {
        let mut state = self.0.lock().map_err(|_| locked())?;
        Ok(state.take())
    }

    fn put(&self, state: LaterState) -> PyResult<()> {
        *self.0.lock().map_err(|_| locked())? = Some(state);
        Ok(())
    }
}

#[pymethods]
impl Later {
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Ok(guard) = self.0.try_lock()
            && let Some(state) = guard.as_ref()
        {
            for el in state.elements.iter().flatten() {
                visit.call(el)?;
            }
            state.classes.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        if let Ok(mut guard) = self.0.lock() {
            *guard = None;
        }
    }

    /// Returns the finished `DOCUMENT_ROOT` ElementTree element without building wrappers.
    #[getter]
    fn document(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let guard = self.0.lock().map_err(|_| locked())?;
        let state = guard
            .as_ref()
            .ok_or_else(|| PyRuntimeError::new_err("already filled"))?;
        state
            .elements
            .get(state.tree.document.0)
            .and_then(Option::as_ref)
            .map(|el| el.clone_ref(py))
            .ok_or_else(|| PyRuntimeError::new_err("missing document element"))
    }

    /// Builds a `DOCUMENT_FRAGMENT` element like `etree.TreeBuilder.getFragment`, keeping `_later`.
    fn fragment(&self, py: Python<'_>, builder: &Bound<'_, PyAny>) -> PyResult<Option<Py<PyAny>>> {
        let fragment_class = builder.getattr(pyo3::intern!(py, "fragmentClass"))?;
        let Some(mut state) = self.take()? else {
            return Ok(None);
        };
        let root = state.tree.open_elements.first().copied();
        let Some(html_id) = root.filter(|_| fragment_class.is(&state.classes.fragment_class))
        else {
            fill_state(py, state, builder)?;
            return Ok(None);
        };
        let made = build_fragment_fast(py, &mut state, html_id);
        self.put(state)?;
        made.map(Some)
    }

    /// Materializes all wrapper objects around the existing ET elements onto `builder`.
    fn fill(&self, py: Python<'_>, builder: &Bound<'_, PyAny>) -> PyResult<()> {
        if let Some(state) = self.take()? {
            fill_state(py, state, builder)?;
        }
        Ok(())
    }
}

fn locked() -> PyErr {
    PyRuntimeError::new_err("locked")
}

fn build_fragment_fast(
    py: Python<'_>,
    state: &mut LaterState,
    html_id: NodeId,
) -> PyResult<Py<PyAny>> {
    let frag_et = state
        .classes
        .et_element
        .bind(py)
        .call1((pyo3::intern!(py, "DOCUMENT_FRAGMENT"),))?;
    let html_et = get_element(py, &state.elements, html_id)?.clone();
    let html_node = state
        .tree
        .node(html_id)
        .map_err(|_| PyRuntimeError::new_err("missing html node"))?;
    let text_attr = pyo3::intern!(py, "text");
    frag_et.setattr(text_attr, html_node.text.as_deref().unwrap_or(""))?;
    html_et.setattr(text_attr, pyo3::intern!(py, ""))?;
    let had_et_children = !html_node.children.is_empty();
    let move_children = html_node.child_nodes.clone();
    move_fragment_children(py, &frag_et, &move_children, &state.elements)?;
    if had_et_children {
        html_et.del_item(PySlice::new(py, 0, isize::MAX, 1))?;
    }
    let frag_id = state.tree.alloc(Node::fragment());
    state
        .tree
        .reparent_children(html_id, frag_id)
        .map_err(|_| PyRuntimeError::new_err("reparent failed"))?;
    let frag_py = frag_et.unbind();
    if state.elements.len() < state.tree.nodes.len() {
        state.elements.resize_with(state.tree.nodes.len(), || None);
    }
    if let Some(slot) = state.elements.get_mut(frag_id.0) {
        *slot = Some(frag_py.clone_ref(py));
    }
    Ok(frag_py)
}

fn move_fragment_children(
    py: Python<'_>,
    frag_et: &Bound<'_, PyAny>,
    children: &[NodeId],
    elements: &[Option<Py<PyAny>>],
) -> PyResult<()> {
    if let [only] = children {
        let cel = get_element(py, elements, *only)?;
        frag_et.call_method1(pyo3::intern!(py, "append"), (cel,))?;
    } else if !children.is_empty() {
        let list = PyList::empty(py);
        for &cid in children {
            list.append(get_element(py, elements, cid)?)?;
        }
        frag_et.call_method1(pyo3::intern!(py, "extend"), (list,))?;
    }
    Ok(())
}

pub(crate) fn get_element<'a, 'py>(
    py: Python<'py>,
    elements: &'a [Option<Py<PyAny>>],
    id: NodeId,
) -> PyResult<&'a Bound<'py, PyAny>> {
    elements
        .get(id.0)
        .and_then(Option::as_ref)
        .map(|el| el.bind(py))
        .ok_or_else(|| PyRuntimeError::new_err("missing element"))
}
