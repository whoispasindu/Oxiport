//! Checks that a Python object uses the library's own methods.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::stop::{Found, Stop};

#[derive(Debug)]
struct Check {
    classes: Vec<Py<PyAny>>,
    methods: Vec<(Py<PyString>, Py<PyAny>)>,
    getattribute: Py<PyAny>,
}

impl Check {
    fn new(
        classes: &[&Bound<'_, PyAny>],
        source: &Bound<'_, PyAny>,
        names: &[&str],
    ) -> PyResult<Self> {
        let py = source.py();
        let methods = names
            .iter()
            .map(|name| {
                let key = PyString::intern(py, name);
                let func = source.getattr(&key)?;
                Ok((key.unbind(), func.unbind()))
            })
            .collect::<PyResult<_>>()?;
        let getattribute = source
            .getattr(pyo3::intern!(py, "__getattribute__"))?
            .unbind();
        Ok(Self {
            classes: classes.iter().map(|c| (*c).clone().unbind()).collect(),
            methods,
            getattribute,
        })
    }

    fn verify(&self, me: &Bound<'_, PyAny>) -> Found<()> {
        let py = me.py();
        let cls = me.get_type();
        let is_exact = self.classes.iter().any(|known| known.is(&cls));
        if !is_exact {
            let Ok(ga) = cls.getattr(pyo3::intern!(py, "__getattribute__")) else {
                return Err(Stop::NotMine);
            };
            if !ga.is(&self.getattribute) {
                return Err(Stop::NotMine);
            }
            for (name, expected) in &self.methods {
                let Ok(found) = cls.getattr(name.bind(py)) else {
                    return Err(Stop::NotMine);
                };
                if !found.is(expected) {
                    return Err(Stop::NotMine);
                }
            }
        }
        let Ok(dict_obj) = me.getattr(pyo3::intern!(py, "__dict__")) else {
            return Err(Stop::NotMine);
        };
        let Ok(dict) = dict_obj.cast_exact::<PyDict>() else {
            return Err(Stop::NotMine);
        };
        for (name, _) in &self.methods {
            if dict.contains(name.bind(py))? {
                return Err(Stop::NotMine);
            }
        }
        Ok(())
    }

    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for class in &self.classes {
            visit.call(class)?;
        }
        for (_, func) in &self.methods {
            visit.call(func)?;
        }
        visit.call(&self.getattribute)
    }
}

/// Holds the library classes and method references used to verify instances.
#[derive(Debug)]
pub struct Owner {
    merge: Check,
    split_once: Check,
    split: Check,
    headers: Check,
    syntax: Check,
    lists_to_dicts: Check,
    split_json: Check,
}

impl Owner {
    /// Captures the library classes and their original method functions.
    pub fn new(
        base: &Bound<'_, PyAny>,
        character: &Bound<'_, PyAny>,
        markdown: &Bound<'_, PyAny>,
        json: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let text_cls = base.get_item("TextSplitter")?;
        let char_cls = character.get_item("CharacterTextSplitter")?;
        let rec_cls = character.get_item("RecursiveCharacterTextSplitter")?;
        let header_cls = markdown.get_item("MarkdownHeaderTextSplitter")?;
        let syntax_cls = markdown.get_item("ExperimentalMarkdownSyntaxTextSplitter")?;
        let json_cls = json.get_item("RecursiveJsonSplitter")?;
        let (headers, syntax) = Self::markdown_checks(&header_cls, &syntax_cls)?;
        Ok(Self {
            merge: Check::new(
                &[&text_cls, &char_cls, &rec_cls],
                &text_cls,
                &["_merge_splits", "_join_docs"],
            )?,
            split_once: Check::new(
                &[&char_cls],
                &char_cls,
                &["split_text", "_merge_splits", "_join_docs"],
            )?,
            split: Check::new(
                &[&rec_cls],
                &rec_cls,
                &["_split_text", "_merge_splits", "_join_docs"],
            )?,
            headers,
            syntax,
            lists_to_dicts: Check::new(&[&json_cls], &json_cls, &["_list_to_dict_preprocessing"])?,
            split_json: Check::new(
                &[&json_cls],
                &json_cls,
                &["_json_size", "_set_nested_dict", "_json_split"],
            )?,
        })
    }

    fn markdown_checks(
        header_cls: &Bound<'_, PyAny>,
        syntax_cls: &Bound<'_, PyAny>,
    ) -> PyResult<(Check, Check)> {
        let header_methods = [
            "split_text",
            "_is_custom_header",
            "aggregate_lines_to_chunks",
        ];
        let syntax_methods = [
            "split_text",
            "_match_header",
            "_match_code",
            "_match_horz",
            "_resolve_header_stack",
            "_resolve_code_chunk",
            "_complete_chunk_doc",
        ];
        Ok((
            Check::new(&[header_cls], header_cls, &header_methods)?,
            Check::new(&[syntax_cls], syntax_cls, &syntax_methods)?,
        ))
    }

    /// Checks `me` for `TextSplitter._merge_splits`.
    pub fn check_merge(&self, me: &Bound<'_, PyAny>) -> Found<()> {
        self.merge.verify(me)
    }

    /// Checks `me` for `CharacterTextSplitter.split_text`.
    pub fn check_split_once(&self, me: &Bound<'_, PyAny>) -> Found<()> {
        self.split_once.verify(me)
    }

    /// Checks `me` for `RecursiveCharacterTextSplitter._split_text`.
    pub fn check_split(&self, me: &Bound<'_, PyAny>) -> Found<()> {
        self.split.verify(me)
    }

    /// Checks `me` for `MarkdownHeaderTextSplitter.split_text`.
    pub fn check_headers(&self, me: &Bound<'_, PyAny>) -> Found<()> {
        self.headers.verify(me)
    }

    /// Checks `me` for `ExperimentalMarkdownSyntaxTextSplitter.split_text`.
    pub fn check_syntax(&self, me: &Bound<'_, PyAny>) -> Found<()> {
        self.syntax.verify(me)
    }

    /// Checks `me` for `RecursiveJsonSplitter._list_to_dict_preprocessing`.
    pub fn check_lists_to_dicts(&self, me: &Bound<'_, PyAny>) -> Found<()> {
        self.lists_to_dicts.verify(me)
    }

    /// Checks `me` for `RecursiveJsonSplitter._json_split`.
    pub fn check_split_json(&self, me: &Bound<'_, PyAny>) -> Found<()> {
        self.split_json.verify(me)
    }

    /// Visits all held Python objects for garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let all = [
            &self.merge,
            &self.split_once,
            &self.split,
            &self.headers,
            &self.syntax,
            &self.lists_to_dicts,
            &self.split_json,
        ];
        for check in all {
            check.traverse(visit)?;
        }
        Ok(())
    }
}
