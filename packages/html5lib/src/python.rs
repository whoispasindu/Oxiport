//! Validating live Python `HTMLParser`, `TreeBuilder`, `HTMLTokenizer`, and stream objects.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyString};

use crate::later::TreeClasses;
use crate::mode::{PHASE_NAMES, Phase};
use crate::names::{NS_HTML, Namespace};
use crate::parser::ParserConfig;
use crate::python_stream::check_tokenizer;
use crate::saved::{EtreeEntry, Saved};
use crate::stop::{Found, Stop};

/// Verified Python objects extracted before running the Rust parser.
pub struct Checked<'py> {
    pub config: ParserConfig,
    pub classes: TreeClasses,
    pub tree_obj: Bound<'py, PyAny>,
    pub phases_dict: Bound<'py, PyDict>,
    pub errors_list: Bound<'py, PyList>,
    pub stream_obj: Bound<'py, PyAny>,
    pub orig_char_encoding: Bound<'py, PyAny>,
}

/// Verifies that `parser_obj` and all its collaborators qualify for the Rust path.
pub fn check_parser<'py>(
    saved: &Saved,
    parser_obj: &Bound<'py, PyAny>,
    etrees: &[Arc<EtreeEntry>],
) -> Found<Checked<'py>> {
    let py = parser_obj.py();
    if !parser_obj.get_type().is(&saved.html_parser) {
        return Err(Stop::NotMine);
    }
    let pdict_any = parser_obj.getattr(pyo3::intern!(py, "__dict__"))?;
    let pdict = pdict_any.cast::<PyDict>().map_err(|_| Stop::NotMine)?;
    let tree_obj = pdict
        .get_item(pyo3::intern!(py, "tree"))?
        .ok_or(Stop::NotMine)?;
    let tree_type = tree_obj.get_type();
    if !etrees
        .iter()
        .any(|entry| tree_type.is(&entry.builder_class))
    {
        return Err(Stop::NotMine);
    }
    saved.guard.check(py)?;
    check_allowed_keys(pdict, PARSER_KEYS)?;
    let (strict, scripting, inner_mode, inner_html) = check_parser_flags(pdict)?;
    let errors_any = pdict
        .get_item(pyo3::intern!(py, "errors"))?
        .ok_or(Stop::NotMine)?;
    let errors_list = errors_any
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?
        .clone();
    if !errors_list.is_empty() {
        return Err(Stop::NotMine);
    }
    let (default_namespace, classes, has_html_root) =
        check_tree(saved, &tree_obj, etrees, inner_mode)?;
    let phases_any = pdict
        .get_item(pyo3::intern!(py, "phases"))?
        .ok_or(Stop::NotMine)?;
    let phases_dict = phases_any
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?
        .clone();
    let phase_obj = pdict
        .get_item(pyo3::intern!(py, "phase"))?
        .ok_or(Stop::NotMine)?;
    let (initial_phase, drop_newline) =
        check_phases(saved, parser_obj, &tree_obj, &phases_dict, &phase_obj)?;
    let tok_obj = pdict
        .get_item(pyo3::intern!(py, "tokenizer"))?
        .ok_or(Stop::NotMine)?;
    let (initial_content, stream_obj, orig_char_encoding, tentative_encoding) =
        check_tokenizer(saved, parser_obj, &tok_obj)?;
    Ok(Checked {
        config: ParserConfig {
            default_namespace,
            strict,
            scripting,
            inner_html,
            initial_phase,
            initial_content,
            drop_newline,
            tentative_encoding,
            has_html_root,
        },
        classes,
        tree_obj,
        phases_dict,
        errors_list,
        stream_obj,
        orig_char_encoding,
    })
}

fn check_parser_flags(pdict: &Bound<'_, PyDict>) -> Found<(bool, bool, bool, Option<String>)> {
    let py = pdict.py();
    let strict = get_exact_bool(pdict, pyo3::intern!(py, "strict"))?;
    let scripting = get_exact_bool(pdict, pyo3::intern!(py, "scripting"))?;
    let inner_mode = get_exact_bool(pdict, pyo3::intern!(py, "innerHTMLMode"))?;
    if get_exact_bool(pdict, pyo3::intern!(py, "firstStartTag"))?
        || !get_exact_bool(pdict, pyo3::intern!(py, "framesetOK"))?
    {
        return Err(Stop::NotMine);
    }
    let compat = pdict
        .get_item(pyo3::intern!(py, "compatMode"))?
        .ok_or(Stop::NotMine)?;
    if compat
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?
        .to_cow()
        .map_err(|_| Stop::NotMine)?
        != "no quirks"
    {
        return Err(Stop::NotMine);
    }
    let inner_html = read_inner_html(pdict, inner_mode)?;
    Ok((strict, scripting, inner_mode, inner_html))
}

fn check_tree(
    saved: &Saved,
    tree_obj: &Bound<'_, PyAny>,
    etrees: &[Arc<EtreeEntry>],
    inner_mode: bool,
) -> Found<(Namespace, TreeClasses, bool)> {
    let py = tree_obj.py();
    let kind = tree_obj.get_type();
    let entry = etrees
        .iter()
        .find(|e| kind.is(&e.builder_class))
        .ok_or(Stop::NotMine)?;
    entry.guard.check(py)?;
    let tdict_any = tree_obj.getattr(pyo3::intern!(py, "__dict__"))?;
    let tdict = tdict_any.cast::<PyDict>().map_err(|_| Stop::NotMine)?;
    check_allowed_keys(tdict, TREE_KEYS)?;
    let default_ns = read_default_ns(tdict)?;
    if get_exact_bool(tdict, pyo3::intern!(py, "_insertFromTable"))? {
        return Err(Stop::NotMine);
    }
    let insert_el = tdict
        .get_item(pyo3::intern!(py, "insertElement"))?
        .ok_or(Stop::NotMine)?;
    if !is_bound_method(py, &insert_el, tree_obj, &saved.insert_normal) {
        return Err(Stop::NotMine);
    }
    let has_html_root = check_tree_state(saved, tdict, entry, inner_mode)?;
    Ok((default_ns, entry.classes.clone_ref(py), has_html_root))
}

fn read_default_ns(tdict: &Bound<'_, PyDict>) -> Found<Namespace> {
    let py = tdict.py();
    let val = tdict
        .get_item(pyo3::intern!(py, "defaultNamespace"))?
        .ok_or(Stop::NotMine)?;
    if val.is_none() {
        Ok(Namespace::None)
    } else if val
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?
        .to_cow()
        .map_err(|_| Stop::NotMine)?
        == NS_HTML
    {
        Ok(Namespace::Html)
    } else {
        Err(Stop::NotMine)
    }
}

fn check_tree_state(
    saved: &Saved,
    tdict: &Bound<'_, PyDict>,
    entry: &EtreeEntry,
    inner_mode: bool,
) -> Found<bool> {
    let py = tdict.py();
    let head = tdict
        .get_item(pyo3::intern!(py, "headPointer"))?
        .ok_or(Stop::NotMine)?;
    let form = tdict
        .get_item(pyo3::intern!(py, "formPointer"))?
        .ok_or(Stop::NotMine)?;
    if !head.is_none() || !form.is_none() {
        return Err(Stop::NotMine);
    }
    let afe = tdict
        .get_item(pyo3::intern!(py, "activeFormattingElements"))?
        .ok_or(Stop::NotMine)?;
    if !afe.get_type().is(&saved.afe_class) || afe.len()? != 0 {
        return Err(Stop::NotMine);
    }
    let open_any = tdict
        .get_item(pyo3::intern!(py, "openElements"))?
        .ok_or(Stop::NotMine)?;
    let open = open_any.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    let doc = tdict
        .get_item(pyo3::intern!(py, "document"))?
        .ok_or(Stop::NotMine)?;
    if !doc.get_type().is(&entry.classes.document_class) {
        return Err(Stop::NotMine);
    }
    let doc_children_any = doc.getattr(pyo3::intern!(py, "_childNodes"))?;
    let doc_children = doc_children_any
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    if inner_mode {
        if open.len() != 1 || doc_children.len() != 1 {
            return Err(Stop::NotMine);
        }
        let root = open.get_item(0)?;
        if !root.is(&doc_children.get_item(0)?) || !root.get_type().is(&entry.classes.element_class)
        {
            return Err(Stop::NotMine);
        }
        Ok(true)
    } else if open.is_empty() && doc_children.is_empty() {
        Ok(false)
    } else {
        Err(Stop::NotMine)
    }
}

fn check_phases(
    saved: &Saved,
    parser_obj: &Bound<'_, PyAny>,
    tree_obj: &Bound<'_, PyAny>,
    phases_dict: &Bound<'_, PyDict>,
    phase_obj: &Bound<'_, PyAny>,
) -> Found<(Phase, bool)> {
    let py = parser_obj.py();
    if phases_dict.len() != PHASE_NAMES.len() {
        return Err(Stop::NotMine);
    }
    let mut current = None;
    for (idx, &name) in PHASE_NAMES.iter().enumerate() {
        let item = phases_dict
            .get_item(PyString::intern(py, name))?
            .ok_or(Stop::NotMine)?;
        let expected_cls = saved.phase_classes.get(idx).ok_or(Stop::NotMine)?;
        if !item.get_type().is(expected_cls)
            || !item.getattr(pyo3::intern!(py, "parser"))?.is(parser_obj)
            || !item.getattr(pyo3::intern!(py, "tree"))?.is(tree_obj)
        {
            return Err(Stop::NotMine);
        }
        if item.is(phase_obj) {
            current = Phase::from_name(name);
        }
    }
    let initial_phase = current.ok_or(Stop::NotMine)?;
    let in_body = phases_dict
        .get_item(pyo3::intern!(py, "inBody"))?
        .ok_or(Stop::NotMine)?;
    let space_fn = in_body.getattr(pyo3::intern!(py, "processSpaceCharacters"))?;
    let drop_newline = if is_bound_method(py, &space_fn, &in_body, &saved.space_non_pre) {
        false
    } else if is_bound_method(py, &space_fn, &in_body, &saved.space_drop_nl) {
        true
    } else {
        return Err(Stop::NotMine);
    };
    let in_tt = phases_dict
        .get_item(pyo3::intern!(py, "inTableText"))?
        .ok_or(Stop::NotMine)?;
    let char_toks_any = in_tt.getattr(pyo3::intern!(py, "characterTokens"))?;
    let char_toks = char_toks_any
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    if !char_toks.is_empty() {
        return Err(Stop::NotMine);
    }
    Ok((initial_phase, drop_newline))
}

pub(crate) fn is_bound_method(
    py: Python<'_>,
    value: &Bound<'_, PyAny>,
    owner: &Bound<'_, PyAny>,
    func: &Py<PyAny>,
) -> bool {
    let Ok(bound_self) = value.getattr(pyo3::intern!(py, "__self__")) else {
        return false;
    };
    let Ok(bound_func) = value.getattr(pyo3::intern!(py, "__func__")) else {
        return false;
    };
    bound_self.is(owner) && bound_func.is(func)
}

pub(crate) fn get_exact_bool(dict: &Bound<'_, PyDict>, key: &Bound<'_, PyString>) -> Found<bool> {
    let val = dict.get_item(key)?.ok_or(Stop::NotMine)?;
    Ok(val
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true())
}

fn read_inner_html(dict: &Bound<'_, PyDict>, inner_mode: bool) -> Found<Option<String>> {
    let py = dict.py();
    let val = dict
        .get_item(pyo3::intern!(py, "innerHTML"))?
        .ok_or(Stop::NotMine)?;
    if inner_mode {
        let s = val.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        Ok(Some(s.to_cow().map_err(|_| Stop::NotMine)?.into_owned()))
    } else if val
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true()
    {
        Err(Stop::NotMine)
    } else {
        Ok(None)
    }
}

pub(crate) fn check_allowed_keys(dict: &Bound<'_, PyDict>, allowed: &[&str]) -> Found<()> {
    for (k, _) in dict.iter() {
        let s = k.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        let name = s.to_cow().map_err(|_| Stop::NotMine)?;
        if !allowed.contains(&name.as_ref()) {
            return Err(Stop::NotMine);
        }
    }
    Ok(())
}

const PARSER_KEYS: &[&str] = &[
    "strict",
    "tree",
    "errors",
    "phases",
    "innerHTMLMode",
    "container",
    "scripting",
    "tokenizer",
    "firstStartTag",
    "log",
    "compatMode",
    "innerHTML",
    "phase",
    "lastPhase",
    "beforeRCDataPhase",
    "framesetOK",
    "originalPhase",
];

const TREE_KEYS: &[&str] = &[
    "defaultNamespace",
    "openElements",
    "activeFormattingElements",
    "headPointer",
    "formPointer",
    "_insertFromTable",
    "insertElement",
    "document",
];
