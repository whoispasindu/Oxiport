//! Plans writes to the existing tree without changing Python state.

use std::collections::HashSet;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyType};

use crate::names::Kind;
use crate::shape::{ObjectShape, Prop, Shape, text};
use crate::stop::{Found, Stop};
use crate::tree::{Access, Strategy, field, string_keys};

/// A write to a checked node or strategy.
#[derive(Debug)]
pub enum Change<'a, 'py> {
    Append(Bound<'py, PyList>, Bound<'py, PyType>, Kind, &'a Shape<'py>),
    Float(Bound<'py, PyDict>),
    Property(Bound<'py, PyDict>, Bound<'py, PyType>, &'a Prop<'py>),
    Required(
        Bound<'py, PyDict>,
        Option<Bound<'py, PySet>>,
        &'a ObjectShape<'py>,
    ),
}

#[derive(Debug)]
struct Plan<'a, 'py> {
    changes: Vec<Change<'a, 'py>>,
    seen: HashSet<usize>,
}

/// Checks all affected paths before exposing any writes.
pub fn check<'a, 'py>(
    access: &mut Access<'_>,
    value: &Bound<'py, PyAny>,
    shape: &'a Shape<'py>,
) -> Found<Vec<Change<'a, 'py>>> {
    let mut plan = Plan {
        changes: Vec::new(),
        seen: HashSet::new(),
    };
    plan.node(access, value, shape)?;
    Ok(plan.changes)
}

impl<'a, 'py> Plan<'a, 'py> {
    fn unique(&mut self, value: &Bound<'py, PyAny>) -> Found<()> {
        if self.seen.insert(value.as_ptr() as usize) {
            Ok(())
        } else {
            Err(Stop::NotMine)
        }
    }

    fn node(
        &mut self,
        access: &mut Access<'_>,
        value: &Bound<'py, PyAny>,
        shape: &'a Shape<'py>,
    ) -> Found<()> {
        let node = access.node(value, true)?;
        if shape.kinds().next().is_none() {
            return Ok(());
        }
        self.unique(node.active.as_any())?;
        for kind in shape.kinds() {
            if let Some(strategy) = node.strategies().find(|strategy| strategy.kind == kind) {
                self.strategy(access, strategy, shape)?;
            } else {
                self.changes.push(Change::Append(
                    node.active.clone(),
                    node.class.clone(),
                    kind,
                    shape,
                ));
            }
        }
        Ok(())
    }

    fn strategy(
        &mut self,
        access: &mut Access<'_>,
        strategy: &Strategy<'py>,
        shape: &'a Shape<'py>,
    ) -> Found<()> {
        let fields = &strategy.fields;
        let py = fields.py();
        self.unique(fields.as_any())?;
        match strategy.kind {
            Kind::Number if shape.float_seen => {
                text(&field(fields, pyo3::intern!(py, "_type"))?)?;
                self.changes.push(Change::Float(fields.clone()));
            }
            Kind::List => {
                let items = field(fields, pyo3::intern!(py, "_items"))?;
                self.node(access, &items, shape.list.as_deref().ok_or(Stop::NotMine)?)?;
            }
            Kind::Object => {
                self.object(access, fields, shape.object.as_ref().ok_or(Stop::NotMine)?)?
            }
            _ => {}
        }
        Ok(())
    }

    fn object(
        &mut self,
        access: &mut Access<'_>,
        fields: &Bound<'py, PyDict>,
        shape: &'a ObjectShape<'py>,
    ) -> Found<()> {
        let py = fields.py();
        let maps = access.properties(fields)?;
        if !maps.patterns.is_empty() {
            return Err(Stop::NotMine);
        }
        self.unique(maps.plain.as_any())?;
        self.unique(maps.patterns.as_any())?;
        string_keys(&mut access.watch, &maps.plain)?;
        if let Some(required) = &maps.required {
            self.unique(required.as_any())?;
            for key in required.as_any().try_iter()? {
                access.watch.step()?;
                text(&key?)?;
            }
        }
        let mut factory = None;
        for prop in &shape.props {
            access.watch.step()?;
            if let Some(child) = maps.plain.get_item(&prop.key)? {
                self.node(access, &child, &prop.shape)?;
            } else {
                if factory.is_none() {
                    let class = maps
                        .plain
                        .getattr(pyo3::intern!(py, "default_factory"))?
                        .cast_into_exact::<PyType>()
                        .map_err(|_| Stop::NotMine)?;
                    access.node_class(&class)?;
                    factory = Some(class);
                }
                let class = factory.as_ref().ok_or(Stop::NotMine)?;
                self.changes
                    .push(Change::Property(maps.plain.clone(), class.clone(), prop));
            }
        }
        self.changes
            .push(Change::Required(fields.clone(), maps.required, shape));
        Ok(())
    }
}
