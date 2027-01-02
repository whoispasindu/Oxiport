//! Index a DFA state and its transitions.

use super::table::{Plan, State, index};
use crate::stop::Watch;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use std::collections::HashMap;

impl State {
    pub(super) fn build(
        obj: Bound<'_, PyAny>,
        nodes: &Bound<'_, PyAny>,
        indices: &HashMap<usize, usize>,
        symbols: &HashMap<usize, usize>,
        watch: &mut Watch,
    ) -> PyResult<Self> {
        let rule = obj.getattr("from_rule")?;
        let name = rule.extract()?;
        let class = nodes
            .cast_exact::<PyDict>()?
            .get_item(&rule)?
            .map(Bound::unbind);
        let arcs = obj.getattr("arcs")?;
        let stmt = arcs
            .cast_exact::<PyDict>()?
            .get_item("stmt")?
            .map(|o| index(indices, &o))
            .transpose()?;
        let transitions = obj.getattr("transitions")?.cast_into_exact::<PyDict>()?;
        let mut plans = HashMap::new();
        for (key, plan) in transitions.iter() {
            watch.step()?;
            let next = index(indices, &plan.getattr("next_dfa")?)?;
            let mut pushes = Vec::new();
            for push in plan.getattr("dfa_pushes")?.cast_exact::<PyList>()?.iter() {
                watch.step()?;
                pushes.push(index(indices, &push)?);
            }
            plans.insert(
                index(symbols, &key)?,
                Plan {
                    next,
                    pushes,
                    object: plan.unbind(),
                },
            );
        }
        let final_ = obj.getattr("is_final")?.extract()?;
        Ok(Self {
            name,
            rule: rule.unbind(),
            class,
            final_,
            stmt,
            object: obj.unbind(),
            transitions: transitions.unbind(),
            plans,
        })
    }
}
