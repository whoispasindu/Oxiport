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

    fn functions(live: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = live.py();
        let func_type = py.import("types")?.getattr("FunctionType")?;
        let mut wanted = Vec::new();
        for entry in live.call_method0("items")?.try_iter()? {
            let pair = entry?;
            let key = pair.get_item(0)?;
            let value = pair.get_item(1)?;
            if value.is_instance(&func_type)?
                && let Ok(name) = key.cast_exact::<PyString>()
            {
                wanted.push((name.clone().unbind(), value.unbind()));
            }
        }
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

fn dict_of<'py>(module: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    module.get_item(name)?.getattr("__dict__")
}

fn create_group(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(
            module,
            &[
                "JsonPointer",
                "PatchOperation",
                "_plain_operation",
                "Mapping",
            ],
        )?,
        Names::new(
            &dict_of(module, "JsonPatch")?,
            &["_get_operation", "operations"],
        )?,
        Names::new(&dict_of(module, "PatchOperation")?, &["__init__"])?,
        Names::new(
            &dict_of(module, "JsonPointer")?,
            &["__init__", "_RE_INVALID_ESCAPE"],
        )?,
    ])
}

fn diff_group(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    let diff_module = [
        "DiffBuilder",
        "_AppendDiffBuilder",
        "_ArrayItems",
        "_ArrayItem",
        "SequenceMatcher",
        "_EXACT_MATCH_LIMIT",
        "_json_copy",
        "_sorted_members",
        "_positional_cost",
        "_path_join",
        "_to_pointer",
        "path_join",
        "_member_name",
        "JsonPointer",
    ];
    let array_items = [
        "step", "gap", "at", "insert", "add", "remove", "reset", "_relabel",
    ];
    Ok(vec![
        Names::new(module, &diff_module)?,
        Names::functions(&dict_of(module, "DiffBuilder")?)?,
        Names::new(&dict_of(module, "_AppendDiffBuilder")?, &["_item_replaced"])?,
        Names::new(&dict_of(module, "_ArrayItems")?, &array_items)?,
        Names::new(&dict_of(module, "_ArrayItem")?, &["index"])?,
        Names::new(&dict_of(module, "json")?, &["dumps", "JSONEncoder"])?,
        Names::new(&dict_of(module, "JsonPointer")?, &["from_parts"])?,
    ])
}

fn copy_group(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![Names::new(
        &dict_of(module, "copy")?,
        &["deepcopy", "_deepcopy_dispatch"],
    )?])
}

fn apply_ops(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(&dict_of(module, "RemoveOperation")?, &["_apply"])?,
        Names::new(&dict_of(module, "AddOperation")?, &["_apply", "_add"])?,
        Names::new(&dict_of(module, "ReplaceOperation")?, &["_apply"])?,
        Names::new(&dict_of(module, "MoveOperation")?, &["_apply"])?,
        Names::new(&dict_of(module, "TestOperation")?, &["_apply"])?,
        Names::new(&dict_of(module, "CopyOperation")?, &["_apply"])?,
        Names::new(&dict_of(module, "AppendOperation")?, &["_apply"])?,
    ])
}

fn apply_group(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    let apply_module = [
        "_NO_JOURNAL",
        "_NullJournal",
        "_json_equal",
        "_to_existing_last",
        "RemoveOperation",
        "AddOperation",
        "ReplaceOperation",
        "MoveOperation",
        "TestOperation",
        "CopyOperation",
        "AppendOperation",
    ];
    let pointer_names = [
        "to_last",
        "walk",
        "get_part",
        "contains",
        "__eq__",
        "_RE_ARRAY_INDEX",
    ];
    let mut group = vec![Names::new(module, &apply_module)?];
    group.extend(apply_ops(module)?);
    group.extend([
        Names::new(
            &dict_of(module, "PatchOperation")?,
            &["apply", "_from_pointer"],
        )?,
        Names::new(
            &dict_of(module, "_NullJournal")?,
            &["setitem", "delitem", "insert", "append"],
        )?,
        Names::new(&dict_of(module, "JsonPatchWithAppend")?, &["operations"])?,
        Names::new(&dict_of(module, "JsonPatch")?, &["_ops"])?,
        Names::new(&dict_of(module, "JsonPointer")?, &pointer_names)?,
    ]);
    Ok(group)
}

fn loader_group(module: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(module, &["multidict"])?,
        Names::new(&dict_of(module, "json")?, &["loads"])?,
    ])
}

/// Everything in the Python module and its helpers that is watched for changes.
#[derive(Debug)]
pub struct Guard {
    create: Vec<Names>,
    diff: Vec<Names>,
    copy: Vec<Names>,
    apply: Vec<Names>,
    loader: Vec<Names>,
    is_same: Py<PyAny>,
}

impl Guard {
    /// Captures the current definitions from the module globals dict.
    pub fn new(module: &Bound<'_, PyAny>, is_same: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            create: create_group(module)?,
            diff: diff_group(module)?,
            copy: copy_group(module)?,
            apply: apply_group(module)?,
            loader: loader_group(module)?,
            is_same: is_same.clone().unbind(),
        })
    }

    fn check(&self, py: Python<'_>, group: &[Names]) -> Found<()> {
        let is_same = self.is_same.bind(py);
        group.iter().try_for_each(|names| names.check(is_same))
    }

    /// Checks names needed to validate a patch.
    pub fn check_create(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.create)
    }

    /// Checks names needed to diff two documents.
    pub fn check_diff(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.diff)
    }

    /// Checks names needed to deepcopy a value.
    pub fn check_copy(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.copy)
    }

    /// Checks names needed to apply a patch.
    pub fn check_apply(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.create)?;
        self.check(py, &self.copy)?;
        self.check(py, &self.apply)
    }

    /// Checks names needed to use the fast JSON loader hook.
    pub fn check_loader(&self, py: Python<'_>) -> Found<()> {
        self.check(py, &self.loader)
    }

    /// Visits all stored Python references for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let all = self
            .create
            .iter()
            .chain(&self.diff)
            .chain(&self.copy)
            .chain(&self.apply)
            .chain(&self.loader);
        for names in all {
            names.traverse(visit)?;
        }
        visit.call(&self.is_same)
    }
}
