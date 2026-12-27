//! Individual operation steps for `apply`.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::copy::{self, Memo};
use crate::equal;
use crate::operation::{Kind, Operation};
use crate::pointer;
use crate::stop::{Found, Stop, Watch};

enum Undo<'py, 'a> {
    Dict(Bound<'py, PyDict>, &'a str),
    List(Bound<'py, PyList>, usize),
}

impl<'py> Undo<'py, '_> {
    fn restore(self, value: Bound<'py, PyAny>) -> PyResult<()> {
        match self {
            Self::Dict(dict, key) => dict.set_item(key, value),
            Self::List(list, idx) => list.insert(idx, value),
        }
    }
}

fn resolve_parent<'py, 'a>(
    doc: &Bound<'py, PyAny>,
    parts: &'a [String],
) -> Found<(Bound<'py, PyAny>, &'a str)> {
    let (last, parents) = parts.split_last().ok_or(Stop::NotMine)?;
    let mut current = doc.clone();
    for part in parents {
        if let Ok(dict) = current.cast_exact::<PyDict>() {
            current = dict.get_item(part.as_str())?.ok_or(Stop::NotMine)?;
        } else if let Ok(list) = current.cast_exact::<PyList>() {
            let idx = pointer::index(part).ok_or(Stop::NotMine)?;
            if idx >= list.len() {
                return Err(Stop::NotMine);
            }
            current = list.get_item(idx)?;
        } else {
            return Err(Stop::NotMine);
        }
    }
    Ok((current, last.as_str()))
}

fn get_existing<'py>(doc: &Bound<'py, PyAny>, parts: &[String]) -> Found<Bound<'py, PyAny>> {
    if parts.is_empty() {
        return Ok(doc.clone());
    }
    let (parent, last) = resolve_parent(doc, parts)?;
    if let Ok(dict) = parent.cast_exact::<PyDict>() {
        return dict.get_item(last)?.ok_or(Stop::NotMine);
    }
    if let Ok(list) = parent.cast_exact::<PyList>() {
        let idx = pointer::index(last).ok_or(Stop::NotMine)?;
        if idx >= list.len() {
            return Err(Stop::NotMine);
        }
        return Ok(list.get_item(idx)?);
    }
    Err(Stop::NotMine)
}

fn add_value<'py>(
    doc: Bound<'py, PyAny>,
    parts: &[String],
    value: Bound<'py, PyAny>,
) -> Found<Bound<'py, PyAny>> {
    if parts.is_empty() {
        return Ok(value);
    }
    let (parent, last) = resolve_parent(&doc, parts)?;
    if let Ok(dict) = parent.cast_exact::<PyDict>() {
        dict.set_item(last, value)?;
        return Ok(doc);
    }
    if let Ok(list) = parent.cast_exact::<PyList>() {
        if last == "-" {
            list.append(value)?;
            return Ok(doc);
        }
        let idx = pointer::index(last).ok_or(Stop::NotMine)?;
        if idx > list.len() {
            return Err(Stop::NotMine);
        }
        list.insert(idx, value)?;
        return Ok(doc);
    }
    Err(Stop::NotMine)
}

fn detach<'py, 'a>(
    doc: &Bound<'py, PyAny>,
    parts: &'a [String],
) -> Found<(Bound<'py, PyAny>, Undo<'py, 'a>)> {
    let (parent, last) = resolve_parent(doc, parts)?;
    if let Ok(dict) = parent.cast_exact::<PyDict>() {
        let value = dict.get_item(last)?.ok_or(Stop::NotMine)?;
        dict.del_item(last)?;
        return Ok((value, Undo::Dict(dict.clone(), last)));
    }
    if let Ok(list) = parent.cast_exact::<PyList>() {
        let idx = pointer::index(last).ok_or(Stop::NotMine)?;
        if idx >= list.len() {
            return Err(Stop::NotMine);
        }
        let value = list.get_item(idx)?;
        list.as_any().del_item(idx)?;
        return Ok((value, Undo::List(list.clone(), idx)));
    }
    Err(Stop::NotMine)
}

fn apply_add<'py>(
    doc: Bound<'py, PyAny>,
    op: &Operation<'py>,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let raw = op.value()?;
    let copied = copy::copy(&raw, &mut Memo::default(), watch)?;
    add_value(doc, &op.path, copied)
}

fn apply_replace<'py>(
    doc: Bound<'py, PyAny>,
    op: &Operation<'py>,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let raw = op.value()?;
    let copied = copy::copy(&raw, &mut Memo::default(), watch)?;
    if op.path.is_empty() {
        return Ok(copied);
    }
    let (parent, last) = resolve_parent(&doc, &op.path)?;
    if let Ok(dict) = parent.cast_exact::<PyDict>() {
        if dict.get_item(last)?.is_none() {
            return Err(Stop::NotMine);
        }
        dict.set_item(last, copied)?;
        return Ok(doc);
    }
    if let Ok(list) = parent.cast_exact::<PyList>() {
        let idx = pointer::index(last).ok_or(Stop::NotMine)?;
        if idx >= list.len() {
            return Err(Stop::NotMine);
        }
        list.set_item(idx, copied)?;
        return Ok(doc);
    }
    Err(Stop::NotMine)
}

fn apply_remove<'py>(doc: Bound<'py, PyAny>, op: &Operation<'py>) -> Found<Bound<'py, PyAny>> {
    if op.path.is_empty() {
        return Err(Stop::NotMine);
    }
    let (parent, last) = resolve_parent(&doc, &op.path)?;
    if let Ok(dict) = parent.cast_exact::<PyDict>() {
        if dict.get_item(last)?.is_none() {
            return Err(Stop::NotMine);
        }
        dict.del_item(last)?;
        return Ok(doc);
    }
    if let Ok(list) = parent.cast_exact::<PyList>() {
        let idx = pointer::index(last).ok_or(Stop::NotMine)?;
        if idx >= list.len() {
            return Err(Stop::NotMine);
        }
        list.as_any().del_item(idx)?;
        return Ok(doc);
    }
    Err(Stop::NotMine)
}

fn apply_move<'py>(doc: Bound<'py, PyAny>, op: &Operation<'py>) -> Found<Bound<'py, PyAny>> {
    let from = op.from.as_deref().ok_or(Stop::NotMine)?;
    if op.path != from && op.path.starts_with(from) {
        return Err(Stop::NotMine);
    }
    if op.path == from {
        if !from.is_empty() {
            let _ = get_existing(&doc, from)?;
        }
        return Ok(doc);
    }
    let (value, undo) = detach(&doc, from)?;
    match add_value(doc, &op.path, value.clone()) {
        Ok(next) => Ok(next),
        Err(stop) => {
            undo.restore(value)?;
            Err(stop)
        }
    }
}

fn apply_copy<'py>(
    doc: Bound<'py, PyAny>,
    op: &Operation<'py>,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let from = op.from.as_deref().ok_or(Stop::NotMine)?;
    let source = get_existing(&doc, from)?;
    let copied = copy::copy(&source, &mut Memo::default(), watch)?;
    add_value(doc, &op.path, copied)
}

fn apply_test<'py>(
    doc: Bound<'py, PyAny>,
    op: &Operation<'py>,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let expected = op.value()?;
    let actual = get_existing(&doc, &op.path)?;
    if equal::equal(&actual, &expected, watch)? {
        Ok(doc)
    } else {
        Err(Stop::NotMine)
    }
}

fn apply_append<'py>(doc: Bound<'py, PyAny>, op: &Operation<'py>) -> Found<Bound<'py, PyAny>> {
    let raw = op.value()?;
    let suffix = raw.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    if op.path.is_empty() {
        return Err(Stop::NotMine);
    }
    let (parent, last) = resolve_parent(&doc, &op.path)?;
    if let Ok(dict) = parent.cast_exact::<PyDict>() {
        let current = dict.get_item(last)?.ok_or(Stop::NotMine)?;
        let old = current
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        dict.set_item(last, old.as_any().add(suffix.as_any())?)?;
        return Ok(doc);
    }
    if let Ok(list) = parent.cast_exact::<PyList>() {
        let idx = pointer::index(last).ok_or(Stop::NotMine)?;
        if idx >= list.len() {
            return Err(Stop::NotMine);
        }
        let current = list.get_item(idx)?;
        let old = current
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        list.set_item(idx, old.as_any().add(suffix.as_any())?)?;
        return Ok(doc);
    }
    Err(Stop::NotMine)
}

/// Applies one operation to `doc`, leaving `doc` unchanged if `Stop::NotMine` is returned.
pub fn apply_one<'py>(
    doc: Bound<'py, PyAny>,
    op: &Operation<'py>,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    match op.kind {
        Kind::Add => apply_add(doc, op, watch),
        Kind::Replace => apply_replace(doc, op, watch),
        Kind::Remove => apply_remove(doc, op),
        Kind::Move => apply_move(doc, op),
        Kind::Copy => apply_copy(doc, op, watch),
        Kind::Test => apply_test(doc, op, watch),
        Kind::Append => apply_append(doc, op),
    }
}
