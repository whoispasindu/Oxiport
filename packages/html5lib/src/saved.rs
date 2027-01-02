//! Saved original Python classes, methods, and guards captured at import time.

use pyo3::exceptions::{PyKeyError, PyRuntimeError};
use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};

use crate::guard::Guard;
use crate::later::TreeClasses;
use crate::mode::PHASE_NAMES;
use crate::watch::{build_guard, non_dunder_keys};

/// One registered `etree.TreeBuilder` class and its guard.
#[derive(Debug)]
pub struct EtreeEntry {
    pub builder_class: Py<PyAny>,
    pub guard: Guard,
    pub classes: TreeClasses,
}

impl EtreeEntry {
    /// Captures a `TreeBuilder` class created by `getETreeBuilder(xml.etree.ElementTree, ...)`.
    pub fn new(cls: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>, saved: &Saved) -> PyResult<Self> {
        let py = cls.py();
        let document_class = cls.getattr(pyo3::intern!(py, "documentClass"))?;
        let doctype_class = cls.getattr(pyo3::intern!(py, "doctypeClass"))?;
        let element_class = cls.getattr(pyo3::intern!(py, "elementClass"))?;
        let comment_class = cls.getattr(pyo3::intern!(py, "commentClass"))?;
        let fragment_class = cls.getattr(pyo3::intern!(py, "fragmentClass"))?;
        let guard = Guard::new(
            same,
            &[
                (
                    cls.clone(),
                    &[
                        "documentClass",
                        "doctypeClass",
                        "elementClass",
                        "commentClass",
                        "fragmentClass",
                        "getDocument",
                        "getFragment",
                    ],
                ),
                (
                    element_class.clone(),
                    &[
                        "__init__",
                        "appendChild",
                        "insertBefore",
                        "removeChild",
                        "insertText",
                        "cloneNode",
                        "reparentChildren",
                        "hasContent",
                        "attributes",
                        "childNodes",
                        "name",
                        "namespace",
                    ],
                ),
                (comment_class.clone(), &["__init__", "data"]),
                (doctype_class.clone(), &["__init__", "publicId", "systemId"]),
                (document_class.clone(), &["__init__"]),
                (fragment_class.clone(), &["__init__"]),
            ],
        )?;
        Ok(Self {
            builder_class: cls.clone().unbind(),
            guard,
            classes: TreeClasses {
                document_class: document_class.unbind(),
                doctype_class: doctype_class.unbind(),
                element_class: element_class.unbind(),
                comment_class: comment_class.unbind(),
                fragment_class: fragment_class.unbind(),
                afe_class: saved.afe_class.clone_ref(py),
                et_element: saved.et_element.clone_ref(py),
                et_comment: saved.et_comment.clone_ref(py),
                allocate: saved.allocate.clone_ref(py),
            },
        })
    }

    /// Visits all Python references for GC traversal.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.builder_class)?;
        self.guard.traverse(visit)?;
        self.classes.traverse(visit)
    }
}

/// Saved original Python classes, methods, and helpers for validation.
#[derive(Debug)]
pub struct Saved {
    pub same: Py<PyAny>,
    pub guard: Guard,
    pub allocate: Py<PyAny>,
    pub html_parser: Py<PyAny>,
    pub tokenizer_class: Py<PyAny>,
    pub unicode_stream: Py<PyAny>,
    pub binary_stream: Py<PyAny>,
    pub afe_class: Py<PyAny>,
    pub et_module: Py<PyAny>,
    pub et_element: Py<PyAny>,
    pub et_comment: Py<PyAny>,
    pub read_chunks: Py<PyAny>,
    pub replay_class: Py<PyAny>,
    pub change_encoding: Py<PyAny>,
    pub phase_classes: Vec<Py<PyAny>>,
    pub data_state: Py<PyAny>,
    pub rcdata_state: Py<PyAny>,
    pub rawtext_state: Py<PyAny>,
    pub script_state: Py<PyAny>,
    pub plaintext_state: Py<PyAny>,
    pub space_non_pre: Py<PyAny>,
    pub space_drop_nl: Py<PyAny>,
    pub insert_normal: Py<PyAny>,
    pub char_errors_ucs4: Py<PyAny>,
}

struct PhaseOwners<'py> {
    classes: Vec<Py<PyAny>>,
    owners: Vec<(Bound<'py, PyAny>, Vec<String>)>,
}
/// The modules and classes of the package that hold what Rust repeats.
#[derive(Debug)]
pub(crate) struct Modules<'py> {
    pub(crate) et_module: Bound<'py, PyAny>,
    pub(crate) parser_mod: Bound<'py, PyAny>,
    pub(crate) html_parser: Bound<'py, PyAny>,
    pub(crate) tok_mod: Bound<'py, PyAny>,
    pub(crate) tokenizer_class: Bound<'py, PyAny>,
    pub(crate) stream_mod: Bound<'py, PyAny>,
    pub(crate) unicode_stream: Bound<'py, PyAny>,
    pub(crate) binary_stream: Bound<'py, PyAny>,
    pub(crate) base_mod: Bound<'py, PyAny>,
    pub(crate) base_builder: Bound<'py, PyAny>,
    pub(crate) afe_class: Bound<'py, PyAny>,
    pub(crate) const_mod: Bound<'py, PyAny>,
}

impl Saved {
    /// Collects all original classes, methods, and guards at package load time.
    pub fn new(
        package: &Bound<'_, PyModule>,
        same: &Bound<'_, PyAny>,
        et_module: &Bound<'_, PyModule>,
        input_helpers: &Bound<'_, PyModule>,
    ) -> PyResult<Self> {
        let py = package.py();
        let mods = load_modules(package, et_module)?;
        let phases_map_any = mods
            .parser_mod
            .getattr(pyo3::intern!(py, "getPhases"))?
            .call1((false,))?;
        let phases_map = phases_map_any.cast::<PyDict>()?;
        let collected = collect_phases(py, phases_map)?;
        let first_phase = collected
            .classes
            .first()
            .ok_or_else(|| PyRuntimeError::new_err("no phases"))?
            .bind(py);
        let mro_any = first_phase.getattr(pyo3::intern!(py, "__mro__"))?;
        let base_phase = mro_any.cast::<PyTuple>()?.get_item(1)?;
        let base_phase_keys = non_dunder_keys(py, &base_phase)?;
        let guard = build_guard(
            same,
            &mods,
            &base_phase,
            &base_phase_keys,
            &collected.owners,
        )?;
        let in_body_cls = phases_map
            .get_item(pyo3::intern!(py, "inBody"))?
            .ok_or_else(|| PyKeyError::new_err("inBody"))?;
        let allocate = py
            .import("builtins")?
            .getattr(pyo3::intern!(py, "object"))?
            .getattr(pyo3::intern!(py, "__new__"))?
            .unbind();
        Ok(Self {
            same: same.clone().unbind(),
            guard,
            allocate,
            data_state: mods
                .tokenizer_class
                .getattr(pyo3::intern!(py, "dataState"))?
                .unbind(),
            rcdata_state: mods
                .tokenizer_class
                .getattr(pyo3::intern!(py, "rcdataState"))?
                .unbind(),
            rawtext_state: mods
                .tokenizer_class
                .getattr(pyo3::intern!(py, "rawtextState"))?
                .unbind(),
            script_state: mods
                .tokenizer_class
                .getattr(pyo3::intern!(py, "scriptDataState"))?
                .unbind(),
            plaintext_state: mods
                .tokenizer_class
                .getattr(pyo3::intern!(py, "plaintextState"))?
                .unbind(),
            space_non_pre: in_body_cls
                .getattr(pyo3::intern!(py, "processSpaceCharactersNonPre"))?
                .unbind(),
            space_drop_nl: in_body_cls
                .getattr(pyo3::intern!(py, "processSpaceCharactersDropNewline"))?
                .unbind(),
            insert_normal: mods
                .base_builder
                .getattr(pyo3::intern!(py, "insertElementNormal"))?
                .unbind(),
            char_errors_ucs4: mods
                .unicode_stream
                .getattr(pyo3::intern!(py, "characterErrorsUCS4"))?
                .unbind(),
            html_parser: mods.html_parser.unbind(),
            tokenizer_class: mods.tokenizer_class.unbind(),
            unicode_stream: mods.unicode_stream.unbind(),
            binary_stream: mods.binary_stream.unbind(),
            afe_class: mods.afe_class.unbind(),
            et_element: et_module.getattr(pyo3::intern!(py, "Element"))?.unbind(),
            et_comment: et_module.getattr(pyo3::intern!(py, "Comment"))?.unbind(),
            et_module: mods.et_module.unbind(),
            read_chunks: input_helpers
                .getattr(pyo3::intern!(py, "read_chunks"))?
                .unbind(),
            replay_class: input_helpers.getattr(pyo3::intern!(py, "Replay"))?.unbind(),
            change_encoding: input_helpers
                .getattr(pyo3::intern!(py, "change_encoding"))?
                .unbind(),
            phase_classes: collected.classes,
        })
    }

    /// Visits all Python references for GC traversal.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.guard.traverse(visit)?;
        let refs = [
            &self.same,
            &self.allocate,
            &self.html_parser,
            &self.tokenizer_class,
            &self.unicode_stream,
            &self.binary_stream,
            &self.afe_class,
            &self.et_module,
            &self.et_element,
            &self.et_comment,
            &self.read_chunks,
            &self.replay_class,
            &self.change_encoding,
            &self.data_state,
            &self.rcdata_state,
            &self.rawtext_state,
            &self.script_state,
            &self.plaintext_state,
            &self.space_non_pre,
            &self.space_drop_nl,
            &self.insert_normal,
            &self.char_errors_ucs4,
        ];
        refs.into_iter()
            .chain(&self.phase_classes)
            .try_for_each(|obj| visit.call(obj))
    }
}

fn load_modules<'py>(
    package: &Bound<'py, PyModule>,
    et_module: &Bound<'py, PyModule>,
) -> PyResult<Modules<'py>> {
    let py = package.py();
    let parser_mod = package.getattr(pyo3::intern!(py, "html5parser"))?;
    let tok_mod = package.getattr(pyo3::intern!(py, "_tokenizer"))?;
    let stream_mod = package.getattr(pyo3::intern!(py, "_inputstream"))?;
    let base_mod = package
        .getattr(pyo3::intern!(py, "treebuilders"))?
        .getattr(pyo3::intern!(py, "base"))?;
    let const_mod = package.getattr(pyo3::intern!(py, "constants"))?;
    Ok(Modules {
        et_module: et_module.clone().into_any(),
        html_parser: parser_mod.getattr(pyo3::intern!(py, "HTMLParser"))?,
        tokenizer_class: tok_mod.getattr(pyo3::intern!(py, "HTMLTokenizer"))?,
        unicode_stream: stream_mod.getattr(pyo3::intern!(py, "HTMLUnicodeInputStream"))?,
        binary_stream: stream_mod.getattr(pyo3::intern!(py, "HTMLBinaryInputStream"))?,
        base_builder: base_mod.getattr(pyo3::intern!(py, "TreeBuilder"))?,
        afe_class: base_mod.getattr(pyo3::intern!(py, "ActiveFormattingElements"))?,
        parser_mod,
        tok_mod,
        stream_mod,
        base_mod,
        const_mod,
    })
}

fn collect_phases<'py>(
    py: Python<'py>,
    phases_map: &Bound<'py, PyDict>,
) -> PyResult<PhaseOwners<'py>> {
    let mut classes = Vec::with_capacity(PHASE_NAMES.len());
    let mut owners = Vec::with_capacity(PHASE_NAMES.len());
    for name in PHASE_NAMES {
        let cls = phases_map
            .get_item(PyString::intern(py, name))?
            .ok_or_else(|| PyKeyError::new_err(name))?;
        owners.push((cls.clone(), non_dunder_keys(py, &cls)?));
        classes.push(cls.unbind());
    }
    Ok(PhaseOwners { classes, owners })
}
