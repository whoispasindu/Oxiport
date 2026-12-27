//! Reads and validates patch objects and their operation dicts.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::pointer;
use crate::stop::{Found, Stop, Watch};
use crate::text;

/// The exact Python classes checked when reading a patch.
#[derive(Debug)]
pub struct PatchClasses {
    pub patch: Py<PyAny>,
    pub patch_with_append: Py<PyAny>,
    pub pointer: Py<PyAny>,
}

impl PatchClasses {
    /// Captures `JsonPatch`, `JsonPatchWithAppend`, and `JsonPointer` from the module globals.
    pub fn new(module: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            patch: module.get_item("JsonPatch")?.unbind(),
            patch_with_append: module.get_item("JsonPatchWithAppend")?.unbind(),
            pointer: module.get_item("JsonPointer")?.unbind(),
        })
    }

    /// Visits all stored Python class references for garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.patch)?;
        visit.call(&self.patch_with_append)?;
        visit.call(&self.pointer)
    }
}

/// The kind of a single JSON Patch operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Remove,
    Add,
    Replace,
    Move,
    Test,
    Copy,
    Append,
}

/// One parsed operation ready to be applied.
pub struct Operation<'py> {
    pub kind: Kind,
    pub path: Vec<String>,
    pub from: Option<Vec<String>>,
    dict: Bound<'py, PyDict>,
}

impl<'py> Operation<'py> {
    /// The `value` at this moment, as an operation can change the ones after it.
    pub fn value(&self) -> Found<Bound<'py, PyAny>> {
        let name = pyo3::intern!(self.dict.py(), "value");
        self.dict.get_item(name)?.ok_or(Stop::NotMine)
    }
}

fn open_patch<'py>(
    me: &Bound<'py, PyAny>,
    classes: &PatchClasses,
) -> Found<(Bound<'py, PyList>, bool)> {
    let py = me.py();
    let cls = me.get_type();
    let allow_append = if cls.is(&classes.patch) {
        false
    } else if cls.is(&classes.patch_with_append) {
        true
    } else {
        return Err(Stop::NotMine);
    };
    let dict = me
        .getattr(pyo3::intern!(py, "__dict__"))?
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    if dict.len() != 2 {
        return Err(Stop::NotMine);
    }
    let pointer_cls = dict
        .get_item(pyo3::intern!(py, "pointer_cls"))?
        .ok_or(Stop::NotMine)?;
    if !pointer_cls.is(&classes.pointer) {
        return Err(Stop::NotMine);
    }
    let patch = dict
        .get_item(pyo3::intern!(py, "patch"))?
        .ok_or(Stop::NotMine)?
        .cast_into_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    Ok((patch, allow_append))
}

fn parse_kind(op: &str, allow_append: bool) -> Found<Kind> {
    match op {
        "remove" => Ok(Kind::Remove),
        "add" => Ok(Kind::Add),
        "replace" => Ok(Kind::Replace),
        "move" => Ok(Kind::Move),
        "test" => Ok(Kind::Test),
        "copy" => Ok(Kind::Copy),
        "append" if allow_append => Ok(Kind::Append),
        _ => Err(Stop::NotMine),
    }
}

fn check_exact_keys(dict: &Bound<'_, PyDict>) -> Found<()> {
    for (key, _) in dict.iter() {
        if !key.is_exact_instance_of::<PyString>() {
            return Err(Stop::NotMine);
        }
    }
    Ok(())
}

fn parse_pointer_value(value: &Bound<'_, PyAny>) -> Found<Vec<String>> {
    let text = value.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let text = text::read(text)?;
    let parts = pointer::parse(&text).ok_or(Stop::NotMine)?;
    Ok(parts
        .into_iter()
        .map(std::borrow::Cow::into_owned)
        .collect())
}

fn read_kind_and_dict<'py>(
    entry: &Bound<'py, PyAny>,
    allow_append: bool,
) -> Found<(Bound<'py, PyDict>, Kind)> {
    let py = entry.py();
    let dict = entry.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
    check_exact_keys(dict)?;
    let op_val = dict
        .get_item(pyo3::intern!(py, "op"))?
        .ok_or(Stop::NotMine)?;
    let op_str = op_val.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let kind = parse_kind(&text::read(op_str)?, allow_append)?;
    Ok((dict.clone(), kind))
}

fn check_entry(entry: &Bound<'_, PyAny>, allow_append: bool) -> Found<()> {
    let py = entry.py();
    let (dict, _) = read_kind_and_dict(entry, allow_append)?;
    let path_val = dict
        .get_item(pyo3::intern!(py, "path"))?
        .ok_or(Stop::NotMine)?;
    let path_str = path_val
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    if pointer::parse(&text::read(path_str)?).is_none() {
        return Err(Stop::NotMine);
    }
    if let Some(from_val) = dict.get_item(pyo3::intern!(py, "from"))?
        && !from_val.is_exact_instance_of::<PyString>()
    {
        return Err(Stop::NotMine);
    }
    Ok(())
}

fn read_entry<'py>(entry: &Bound<'py, PyAny>, allow_append: bool) -> Found<Operation<'py>> {
    let py = entry.py();
    let (dict, kind) = read_kind_and_dict(entry, allow_append)?;
    let path_val = dict
        .get_item(pyo3::intern!(py, "path"))?
        .ok_or(Stop::NotMine)?;
    let path = parse_pointer_value(&path_val)?;
    let from = match dict.get_item(pyo3::intern!(py, "from"))? {
        Some(from_val) => Some(parse_pointer_value(&from_val)?),
        None if matches!(kind, Kind::Move | Kind::Copy) => return Err(Stop::NotMine),
        None => None,
    };
    Ok(Operation {
        kind,
        path,
        from,
        dict,
    })
}

/// Validates every operation in `me.patch` without constructing operation objects.
pub fn check(me: &Bound<'_, PyAny>, classes: &PatchClasses) -> Found<()> {
    let (patch, allow_append) = open_patch(me, classes)?;
    let mut watch = Watch::default();
    for entry in patch.iter() {
        watch.step()?;
        check_entry(&entry, allow_append)?;
    }
    Ok(())
}

/// Reads and validates all operations in `me.patch` for `apply`.
pub fn read_all<'py>(me: &Bound<'py, PyAny>, classes: &PatchClasses) -> Found<Vec<Operation<'py>>> {
    let (patch, allow_append) = open_patch(me, classes)?;
    let mut ops = Vec::with_capacity(patch.len());
    let mut watch = Watch::default();
    for entry in patch.iter() {
        watch.step()?;
        ops.push(read_entry(&entry, allow_append)?);
    }
    Ok(ops)
}
