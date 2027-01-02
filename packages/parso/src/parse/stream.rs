//! Consume one external token, leaving the live Stack visible between yields.

use crate::library::Data;
use crate::stop::{Found, Stop, Watch};
use crate::tokenize::{KINDS, Kind};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

fn transition<'py>(
    parser: &Bound<'py, PyAny>,
    typ: &Bound<'py, PyAny>,
    text: &Bound<'py, PyAny>,
    kind: Kind,
) -> Found<Bound<'py, PyAny>> {
    let py = parser.py();
    if matches!(kind, Kind::Name | Kind::Op) {
        let grammar = parser.getattr(pyo3::intern!(py, "_pgen_grammar"))?;
        let words = grammar.getattr(pyo3::intern!(py, "reserved_syntax_strings"))?;
        if let Some(word) = words
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::NotMine)?
            .get_item(text)?
        {
            return Ok(word);
        }
    }
    Ok(typ.clone())
}

fn plan<'py>(
    stack: &Bound<'py, PyList>,
    label: &Bound<'py, PyAny>,
) -> Found<(usize, Bound<'py, PyAny>)> {
    let py = stack.py();
    let mut watch = Watch::default();
    for (i, frame) in stack.iter().rev().enumerate() {
        watch.step()?;
        let state = frame.getattr(pyo3::intern!(py, "dfa"))?;
        let transitions = state.getattr(pyo3::intern!(py, "transitions"))?;
        if let Some(p) = transitions
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::NotMine)?
            .get_item(label)?
        {
            return Ok((i, p));
        }
        if !state.getattr(pyo3::intern!(py, "is_final"))?.is_truthy()? {
            break;
        }
    }
    Err(Stop::NotMine)
}

pub(crate) fn advance(
    d: &Data,
    parser: &Bound<'_, PyAny>,
    token: &Bound<'_, PyAny>,
) -> Found<bool> {
    let py = parser.py();
    if !token.get_type().is(&d.token) {
        return Err(Stop::NotMine);
    }
    let t = token.cast::<PyTuple>().map_err(|_| Stop::NotMine)?;
    let typ = t.get_item(0)?;
    let value = t.get_item(1)?;
    crate::lines::text(&value)?;
    let prefix = t.get_item(3)?;
    if !prefix.is_exact_instance_of::<PyString>()
        || !t.get_item(2)?.is_exact_instance_of::<PyTuple>()
    {
        return Err(Stop::NotMine);
    }
    let kind = KINDS
        .iter()
        .zip(&d.types)
        .find(|(_, ty)| typ.is(*ty))
        .map(|(k, _)| *k)
        .ok_or(Stop::NotMine)?;
    let label = transition(parser, &typ, &value, kind)?;
    let stack = parser.getattr(pyo3::intern!(py, "stack"))?;
    let stack = stack.cast::<PyList>().map_err(|_| Stop::NotMine)?;
    let (pops, plan) = plan(stack, &label)?;
    let keyword = kind == Kind::Name && !label.is(&typ);
    let cls = d
        .classes
        .get(if keyword { KINDS.len() } else { kind as usize })
        .ok_or(Stop::NotMine)?;
    apply(d, parser, stack, pops, &plan)?;
    let leaf = cls.bind(py).call1((value, t.get_item(2)?, prefix))?;
    stack
        .get_item(stack.len().saturating_sub(1))?
        .getattr(pyo3::intern!(py, "nodes"))?
        .call_method1(pyo3::intern!(py, "append"), (leaf,))?;
    Ok(true)
}

fn apply(
    d: &Data,
    parser: &Bound<'_, PyAny>,
    stack: &Bound<'_, PyList>,
    pops: usize,
    plan: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let py = parser.py();
    let mut watch = Watch::default();
    for _ in 0..pops {
        watch.step()?;
        parser.call_method0(pyo3::intern!(py, "_pop"))?;
    }
    let mut top = stack.get_item(stack.len().saturating_sub(1))?;
    top.setattr(
        pyo3::intern!(py, "dfa"),
        plan.getattr(pyo3::intern!(py, "next_dfa"))?,
    )?;
    for push in plan.getattr(pyo3::intern!(py, "dfa_pushes"))?.try_iter()? {
        watch.step()?;
        top = d.frame.bind(py).call1((push?,))?;
        stack.append(&top)?;
    }
    Ok(())
}
