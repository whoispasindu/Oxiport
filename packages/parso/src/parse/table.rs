//! Compile pgen objects to indices. The Python grammar keeps ownership of its rules.

use crate::stop::{Found, Stop, Watch};
use crate::tokenize::Kind;
use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use std::collections::HashMap;

type Object = Py<PyAny>;

pub(super) struct Plan {
    pub next: usize,
    pub pushes: Vec<usize>,
    pub object: Object,
}

pub(super) struct State {
    pub name: String,
    pub rule: Object,
    pub class: Option<Object>,
    pub final_: bool,
    pub stmt: Option<usize>,
    pub object: Object,
    pub transitions: Py<PyDict>,
    pub plans: HashMap<usize, Plan>,
}

pub(super) struct Tables {
    pub states: Vec<State>,
    pub labels: Vec<Object>,
    pub reserved: HashMap<String, usize>,
    rules: Object,
    keywords: Py<PyDict>,
    pub start: usize,
}

fn id(obj: &Bound<'_, PyAny>) -> usize {
    obj.as_ptr() as usize
}

type Numbered<'py> = (Vec<Bound<'py, PyAny>>, HashMap<usize, usize>);

fn number<'py>(rules: &Bound<'py, PyDict>, watch: &mut Watch) -> PyResult<Numbered<'py>> {
    let mut objects = Vec::new();
    let mut indices = HashMap::new();
    for (_, states) in rules.iter() {
        for obj in states.cast_exact::<PyList>()?.iter() {
            watch.step()?;
            indices.insert(id(&obj), objects.len());
            objects.push(obj);
        }
    }
    Ok((objects, indices))
}

impl Tables {
    pub fn build(
        grammar: &Bound<'_, PyAny>,
        types: &Bound<'_, PyAny>,
        nodes: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let rules = grammar
            .getattr("nonterminal_to_dfas")?
            .cast_into_exact::<PyDict>()?;
        let keywords = grammar
            .getattr("reserved_syntax_strings")?
            .cast_into_exact::<PyDict>()?;
        let mut watch = Watch::default();
        let mut labels = Vec::new();
        for item in types.try_iter()? {
            watch.step()?;
            labels.push(item?.unbind());
        }
        let mut reserved = HashMap::new();
        for (key, value) in keywords.iter() {
            watch.step()?;
            reserved.insert(key.extract()?, labels.len());
            labels.push(value.unbind());
        }
        let (objects, indices) = number(&rules, &mut watch)?;
        if objects.len().saturating_mul(labels.len()) > 4_000_000 {
            return Err(pyo3::exceptions::PyValueError::new_err("large grammar"));
        }
        let first = rules.as_any().get_item("file_input")?.get_item(0)?;
        let start = index(&indices, &first)?;
        let mut table = Self {
            states: Vec::new(),
            labels,
            reserved,
            rules: rules.into_any().unbind(),
            keywords: keywords.unbind(),
            start,
        };
        let symbols = table
            .labels
            .iter()
            .enumerate()
            .map(|(i, o)| (o.as_ptr() as usize, i))
            .collect();
        for obj in objects {
            let state = State::build(obj, nodes, &indices, &symbols, &mut watch)?;
            table.states.push(state);
        }
        Ok(table)
    }

    pub fn state(&self, i: usize) -> Found<&State> {
        self.states.get(i).ok_or(Stop::NotMine)
    }

    pub fn check(&self, grammar: &Bound<'_, PyAny>) -> Found<()> {
        let py = grammar.py();
        if !grammar
            .getattr(pyo3::intern!(py, "nonterminal_to_dfas"))?
            .is(&self.rules)
            || !grammar
                .getattr(pyo3::intern!(py, "reserved_syntax_strings"))?
                .is(&self.keywords)
            || !self
                .rules
                .bind(py)
                .get_item(pyo3::intern!(py, "file_input"))?
                .get_item(0)?
                .is(&self.state(self.start)?.object)
            || self.keywords.bind(py).len() != self.reserved.len()
        {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    pub fn symbol(&self, py: Python<'_>, kind: Kind, value: &str) -> Found<usize> {
        if matches!(kind, Kind::Name | Kind::Op) {
            let live = self.keywords.bind(py).get_item(value)?;
            match (self.reserved.get(value), live) {
                (Some(&n), Some(v)) if self.labels.get(n).is_some_and(|l| v.is(l)) => return Ok(n),
                (None, None) => (),
                _ => return Err(Stop::NotMine),
            }
        }
        Ok(kind as usize)
    }

    pub fn plan(
        &self,
        py: Python<'_>,
        i: usize,
        label: usize,
        checked: &mut [bool],
    ) -> Found<Option<&Plan>> {
        let state = self.state(i)?;
        let plan = state.plans.get(&label);
        let slot = i.saturating_mul(self.labels.len()).saturating_add(label);
        let seen = checked.get_mut(slot).ok_or(Stop::NotMine)?;
        if *seen {
            return Ok(plan);
        }
        let obj = state.object.bind(py);
        if state.name == "suite" {
            let arcs = obj.getattr(pyo3::intern!(py, "arcs"))?;
            let stmt = arcs
                .cast_exact::<PyDict>()
                .map_err(|_| Stop::NotMine)?
                .get_item(pyo3::intern!(py, "stmt"))?;
            match (stmt, state.stmt) {
                (Some(actual), Some(n)) if actual.is(&self.state(n)?.object) => (),
                (None, None) => (),
                _ => return Err(Stop::NotMine),
            }
        }
        if !obj
            .getattr(pyo3::intern!(py, "transitions"))?
            .is(&state.transitions)
            || !obj.getattr(pyo3::intern!(py, "from_rule"))?.is(&state.rule)
            || obj.getattr(pyo3::intern!(py, "is_final"))?.is_truthy()? != state.final_
        {
            return Err(Stop::NotMine);
        }
        let key = self.labels.get(label).ok_or(Stop::NotMine)?;
        let found = state.transitions.bind(py).get_item(key)?;
        match (plan, found) {
            (Some(p), Some(live)) if live.is(&p.object) => {
                p.check(self, &live)?;
            }
            (None, None) => (),
            _ => return Err(Stop::NotMine),
        }
        *seen = true;
        Ok(plan)
    }

    fn visit(&self, v: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        v.call(&self.rules)?;
        v.call(&self.keywords)?;
        for l in &self.labels {
            v.call(l)?;
        }
        for s in &self.states {
            v.call(&s.object)?;
            v.call(&s.rule)?;
            v.call(&s.class)?;
            v.call(&s.transitions)?;
            for p in s.plans.values() {
                v.call(&p.object)?;
            }
        }
        Ok(())
    }
}

pub(super) fn index(map: &HashMap<usize, usize>, obj: &Bound<'_, PyAny>) -> PyResult<usize> {
    map.get(&id(obj))
        .copied()
        .ok_or_else(|| pyo3::exceptions::PyValueError::new_err("unknown DFA"))
}

impl Plan {
    fn check(&self, t: &Tables, live: &Bound<'_, PyAny>) -> Found<()> {
        let py = live.py();
        let pushes = live.getattr(pyo3::intern!(py, "dfa_pushes"))?;
        let pushes = pushes.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
        if pushes.len() != self.pushes.len()
            || !live
                .getattr(pyo3::intern!(py, "next_dfa"))?
                .is(&t.state(self.next)?.object)
        {
            return Err(Stop::NotMine);
        }
        let mut watch = Watch::default();
        for (i, item) in self.pushes.iter().zip(pushes.iter()) {
            watch.step()?;
            if !item.is(&t.state(*i)?.object) {
                return Err(Stop::NotMine);
            }
        }
        Ok(())
    }
}

/// A weakly keyed cache entry for one generated grammar.
#[pyclass(module = "oxiport_parso._core")]
pub(crate) struct Compiled(pub(super) Option<Tables>);

#[pymethods]
impl Compiled {
    #[new]
    fn new(
        grammar: &Bound<'_, PyAny>,
        types: &Bound<'_, PyAny>,
        nodes: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Tables::build(grammar, types, nodes).map(|table| Self(Some(table)))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(t) = &self.0 {
            t.visit(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }
}
