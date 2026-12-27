//! Notices when a program has changed something that the Rust code repeats.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::stop::{Found, Stop};

/// The names of a module or a class, and what they stood for when the library was loaded.
#[derive(Debug)]
struct Names {
    live: Py<PyAny>,
    saved: Py<PyAny>,
    /// How many names there are. A new one can hide a function of Python itself.
    count: AtomicUsize,
    /// The names that matter, with their values.
    wanted: Vec<(Py<PyString>, Py<PyAny>)>,
}

impl Names {
    fn new(live: &Bound<'_, PyAny>, wanted: &[&str]) -> PyResult<Self> {
        let py = live.py();
        let wanted = wanted
            .iter()
            .map(|name| {
                let name = PyString::intern(py, name);
                Ok((name.clone().unbind(), live.get_item(name)?.unbind()))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            live: live.clone().unbind(),
            saved: live.call_method0("copy")?.unbind(),
            count: AtomicUsize::new(live.len()?),
            wanted,
        })
    }

    fn is_unchanged(&self, py: Python<'_>) -> PyResult<bool> {
        let live = self.live.bind(py);
        for (name, value) in &self.wanted {
            if !live.get_item(name)?.is(value) {
                return Ok(false);
            }
        }
        Ok(live.len()? == self.count.load(Ordering::Relaxed))
    }

    /// Leaves the work to the original code if there is a change. `is_same` tells whether Python itself made it.
    fn check(&self, is_same: &Bound<'_, PyAny>) -> Found<()> {
        let py = is_same.py();
        if matches!(self.is_unchanged(py), Ok(true)) {
            return Ok(());
        }
        if !is_same.call1((&self.live, &self.saved))?.is_truthy()? {
            return Err(Stop::NotMine);
        }
        self.count
            .store(self.live.bind(py).len()?, Ordering::Relaxed);
        Ok(())
    }

    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.live)?;
        visit.call(&self.saved)?;
        for (_, value) in &self.wanted {
            visit.call(value)?;
        }
        Ok(())
    }
}

fn class_dict<'py>(globals: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    globals.get_item(name)?.getattr("__dict__")
}

fn module_dict<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    py.import(name)?.getattr("__dict__")
}

fn build_texts(
    base: &Bound<'_, PyAny>,
    character: &Bound<'_, PyAny>,
    re_dict: &Bound<'_, PyAny>,
) -> PyResult<[Names; 6]> {
    Ok([
        Names::new(base, &["logger", "copy"])?,
        Names::new(character, &["re", "_split_text_with_regex"])?,
        Names::new(
            &class_dict(base, "TextSplitter")?,
            &["_merge_splits", "_join_docs"],
        )?,
        Names::new(
            &class_dict(character, "RecursiveCharacterTextSplitter")?,
            &["_split_text"],
        )?,
        Names::new(
            &class_dict(character, "CharacterTextSplitter")?,
            &["split_text"],
        )?,
        Names::new(re_dict, &["search", "split", "escape"])?,
    ])
}

fn build_headers(markdown: &Bound<'_, PyAny>) -> PyResult<[Names; 2]> {
    Ok([
        Names::new(markdown, &["re", "Document"])?,
        Names::new(
            &class_dict(markdown, "MarkdownHeaderTextSplitter")?,
            &[
                "split_text",
                "_is_custom_header",
                "aggregate_lines_to_chunks",
            ],
        )?,
    ])
}

fn build_syntax(markdown: &Bound<'_, PyAny>, re_dict: &Bound<'_, PyAny>) -> PyResult<[Names; 3]> {
    let methods = [
        "split_text",
        "_match_header",
        "_match_code",
        "_match_horz",
        "_resolve_header_stack",
        "_resolve_code_chunk",
        "_complete_chunk_doc",
    ];
    Ok([
        Names::new(markdown, &["re", "Document"])?,
        Names::new(
            &class_dict(markdown, "ExperimentalMarkdownSyntaxTextSplitter")?,
            &methods,
        )?,
        Names::new(re_dict, &["match"])?,
    ])
}

fn build_json(json: &Bound<'_, PyAny>, std_json: &Bound<'_, PyAny>) -> PyResult<[Names; 3]> {
    let methods = [
        "_json_size",
        "_set_nested_dict",
        "_list_to_dict_preprocessing",
        "_json_split",
    ];
    Ok([
        Names::new(json, &["json"])?,
        Names::new(&class_dict(json, "RecursiveJsonSplitter")?, &methods)?,
        Names::new(std_json, &["dumps"])?,
    ])
}

/// Everything that is watched for monkeypatching.
#[derive(Debug)]
pub struct Guard {
    texts: [Names; 6],
    headers: [Names; 2],
    syntax: [Names; 3],
    json: [Names; 3],
    copy: [Names; 1],
    is_same: Py<PyAny>,
}

impl Guard {
    /// Captures the original bindings of the modules and classes.
    pub fn new(
        base: &Bound<'_, PyAny>,
        character: &Bound<'_, PyAny>,
        markdown: &Bound<'_, PyAny>,
        json: &Bound<'_, PyAny>,
        is_same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let py = base.py();
        let re_dict = module_dict(py, "re")?;
        let std_json = module_dict(py, "json")?;
        let std_copy = module_dict(py, "copy")?;
        Ok(Self {
            texts: build_texts(base, character, &re_dict)?,
            headers: build_headers(markdown)?,
            syntax: build_syntax(markdown, &re_dict)?,
            json: build_json(json, &std_json)?,
            copy: [Names::new(&std_copy, &["deepcopy", "_deepcopy_dispatch"])?],
            is_same: is_same.clone().unbind(),
        })
    }

    fn check(&self, py: Python<'_>, all: &[Names]) -> Found<()> {
        let is_same = self.is_same.bind(py);
        all.iter().try_for_each(|names| names.check(is_same))
    }

    /// Checks bindings used by character and recursive text splitters.
    pub fn check_texts(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.texts)
    }

    /// Checks bindings used by `MarkdownHeaderTextSplitter`.
    pub fn check_headers(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.headers)
    }

    /// Checks bindings used by `ExperimentalMarkdownSyntaxTextSplitter`.
    pub fn check_syntax(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.syntax)
    }

    /// Checks bindings used by `RecursiveJsonSplitter`.
    pub fn check_json(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.json)
    }

    /// Checks bindings used by `copy.deepcopy`.
    pub fn check_copy(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.copy)
    }

    /// Visits all held Python objects for garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let all = self
            .texts
            .iter()
            .chain(&self.headers)
            .chain(&self.syntax)
            .chain(&self.json)
            .chain(&self.copy);
        for names in all {
            names.traverse(visit)?;
        }
        visit.call(&self.is_same)
    }
}
