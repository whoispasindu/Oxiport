//! Checked entry points for the Python hooks.
use crate::guard::Guard;
use crate::layout::{Letter, Params, Plan, Rect};
use crate::objects;
use crate::render::{
    self as rendering, Run,
    geometry::{number, tuple},
};
use crate::stop::{Found, Stop, Watch, finish};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PyString, PyTuple};

pub fn rect(value: &Bound<'_, PyAny>) -> Found<Rect> {
    let t = tuple(value, 4)?;
    let get = |i| number(&t.get_item(i)?);
    Rect {
        x: get(0)?,
        y: get(1)?,
        r: get(2)?,
        t: get(3)?,
    }
    .check()
}

impl Params {
    pub fn read(obj: &Bound<'_, PyAny>) -> Found<Self> {
        let attr = |key: &str| obj.getattr(key).map_err(|_| Stop::NotMine);
        let get = |key: &str| number(&attr(key)?);
        let flow = attr("boxes_flow")?;
        let vertical = attr("detect_vertical")?;
        if !vertical.is_exact_instance_of::<PyBool>() {
            return Err(Stop::NotMine);
        }
        Ok(Self {
            overlap: get("line_overlap")?,
            chars: get("char_margin")?,
            words: get("word_margin")?,
            margin: get("line_margin")?,
            vertical: vertical.is_truthy()?,
            flow: if flow.is_none() {
                None
            } else {
                Some(number(&flow)?)
            },
        })
    }
}

#[pyfunction]
pub fn render<'py>(
    args: &Bound<'py, PyTuple>,
    info: &Bound<'py, PyTuple>,
    vertical: bool,
) -> PyResult<Option<Bound<'py, PyTuple>>> {
    finish(rendering::make(args, info, vertical))
}

#[pyfunction]
pub fn analyze<'py>(
    guard: &Guard,
    module: Bound<'py, PyAny>,
    chars: Bound<'py, PyList>,
    page: Bound<'py, PyAny>,
    params: Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    finish(
        guard
            .check(chars.py())
            .and_then(|()| objects::analyze(module, chars, page, params)),
    )
}

type Pieces<'py> = Vec<Bound<'py, PyString>>;

fn emit<'py>(
    plan: &Plan,
    i: usize,
    strings: &Pieces<'py>,
    out: &mut Pieces<'py>,
    w: &mut Watch,
    py: Python<'py>,
) -> Found<()> {
    for item in &plan.line(i)?.items {
        w.step()?;
        out.push(match item {
            Some(j) => strings.get(*j).ok_or(Stop::NotMine)?.clone(),
            None => pyo3::intern!(py, " ").clone(),
        });
    }
    out.push(pyo3::intern!(py, "\n").clone());
    Ok(())
}

fn collect<'py>(items: &Bound<'py, PyList>, w: &mut Watch) -> Found<(Vec<Letter>, Pieces<'py>)> {
    let mut letters = Vec::new();
    let mut strings = Vec::new();
    for batch in items.iter() {
        w.step()?;
        let run = batch
            .get_item(0)?
            .cast_into::<Run>()
            .map_err(|_| Stop::NotMine)?;
        let texts = batch.get_item(1)?.get_item(0)?;
        let mut table = Vec::new();
        for value in texts.try_iter()? {
            w.step()?;
            let s = value?
                .cast_into_exact::<PyString>()
                .map_err(|_| Stop::NotMine)?;
            let t = s.to_cow().map_err(|_| Stop::NotMine)?;
            let blank = t
                .chars()
                .all(|c| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c));
            table.push((blank, t.is_empty(), s));
        }
        for g in &run.get().glyphs {
            w.step()?;
            let (blank, empty, s) = table.get(g.text).ok_or(Stop::NotMine)?;
            letters.push(Letter {
                rect: g.rect,
                blank: *blank,
                empty: *empty,
            });
            strings.push(s.clone());
        }
    }
    Ok((letters, strings))
}

fn output<'py>(
    items: &Bound<'py, PyList>,
    bbox: &Bound<'py, PyAny>,
    params: &Bound<'py, PyAny>,
) -> Found<(Pieces<'py>, Pieces<'py>)> {
    let py = items.py();
    let mut w = Watch::default();
    let (letters, strings) = collect(items, &mut w)?;
    if params.is_none() || letters.is_empty() {
        return Ok((strings, Vec::new()));
    }
    let p = Params::read(params)?;
    let page = rect(bbox)?;
    let plan = py.detach(|| crate::layout::analyze(&letters, page, p))?;
    let mut out = Vec::new();
    for &id in &plan.order {
        w.step()?;
        for &i in &plan.node(id)?.children {
            emit(&plan, i, &strings, &mut out, &mut w, py)?;
        }
        out.push(pyo3::intern!(py, "\n").clone());
    }
    let mut empty = Vec::new();
    for &i in &plan.empties {
        emit(&plan, i, &strings, &mut empty, &mut w, py)?;
    }
    Ok((out, empty))
}

#[pyfunction]
pub fn text<'py>(
    guard: &Guard,
    items: &Bound<'py, PyList>,
    bbox: &Bound<'py, PyAny>,
    params: &Bound<'py, PyAny>,
) -> PyResult<Option<(Pieces<'py>, Pieces<'py>)>> {
    finish(
        guard
            .check(items.py())
            .and_then(|()| output(items, bbox, params)),
    )
}
