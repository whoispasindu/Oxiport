//! Reads only the original node and strategy layouts.

use std::collections::HashSet;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyString, PyTuple, PyType};

use crate::names::{Kind, Names};
use crate::shape::text;
use crate::stop::{Found, Stop, Watch};

/// Checks shared by the two walks, with a cache local to this call.
#[derive(Debug)]
pub struct Access<'a> {
    pub names: &'a Names,
    pub watch: Watch,
    classes: HashSet<usize>,
}

/// The state of an original node.
#[derive(Debug)]
pub struct Node<'py> {
    pub class: Bound<'py, PyType>,
    pub active: Bound<'py, PyList>,
    first: Option<Strategy<'py>>,
    others: Vec<Strategy<'py>>,
}

impl<'py> Node<'py> {
    pub fn strategies(&self) -> impl Iterator<Item = &Strategy<'py>> {
        self.first.iter().chain(&self.others)
    }

    pub fn single_strategy(&self) -> Option<&Strategy<'py>> {
        if self.others.is_empty() {
            return self.first.as_ref();
        }
        None
    }
}

/// One stock strategy and its instance dictionary.
#[derive(Debug)]
pub struct Strategy<'py> {
    pub kind: Kind,
    pub fields: Bound<'py, PyDict>,
}

/// The two property maps and the required set of an object strategy.
#[derive(Debug)]
pub struct Properties<'py> {
    pub plain: Bound<'py, PyDict>,
    pub patterns: Bound<'py, PyDict>,
    pub required: Option<Bound<'py, PySet>>,
}

impl<'a> Access<'a> {
    pub fn new(names: &'a Names, watch: Watch) -> Self {
        Self {
            names,
            watch,
            classes: HashSet::new(),
        }
    }

    pub fn node_class(&mut self, class: &Bound<'_, PyType>) -> Found<()> {
        let py = class.py();
        if class.is(&self.names.node) || self.classes.contains(&(class.as_ptr() as usize)) {
            return Ok(());
        }
        if !class.get_type().is(py.get_type::<PyType>()) {
            return Err(Stop::NotMine);
        }
        let bases = class
            .getattr(pyo3::intern!(py, "__bases__"))?
            .cast_into_exact::<PyTuple>()
            .map_err(|_| Stop::NotMine)?;
        if bases.len() != 1 || !bases.get_item(0)?.is(&self.names.node) {
            return Err(Stop::NotMine);
        }
        let own = class.getattr(pyo3::intern!(py, "__dict__"))?;
        if own.len()? != self.names.class_names.len()
            || self
                .names
                .class_names
                .iter()
                .any(|name| own.get_item(name).is_err())
            || !own
                .get_item(pyo3::intern!(py, "STRATEGIES"))?
                .is(&self.names.basic)
        {
            return Err(Stop::NotMine);
        }
        self.classes.insert(class.as_ptr() as usize);
        Ok(())
    }

    pub fn node<'py>(&mut self, value: &Bound<'py, PyAny>, adding: bool) -> Found<Node<'py>> {
        self.watch.step()?;
        let py = value.py();
        let class = value.get_type();
        self.node_class(&class)?;
        let fields = instance_dict(value, 1)?;
        let (key, active) = fields.iter().next().ok_or(Stop::NotMine)?;
        if !named(&key, &[pyo3::intern!(py, "_active_strategies")])? {
            return Err(Stop::NotMine);
        }
        let active = active
            .cast_into_exact::<PyList>()
            .map_err(|_| Stop::NotMine)?;
        let mut node = Node {
            class,
            active,
            first: None,
            others: Vec::new(),
        };
        for value in node.active.iter() {
            let class = value.get_type();
            let kind = Kind::ALL
                .into_iter()
                .find(|kind| class.is(self.names.class(py, *kind)))
                .ok_or(Stop::NotMine)?;
            if (adding && matches!(kind, Kind::Tuple | Kind::Typeless))
                || node.strategies().any(|strategy| strategy.kind == kind)
            {
                return Err(Stop::NotMine);
            }
            let strategy = Strategy::read(&value, kind)?;
            if node.first.is_none() {
                node.first = Some(strategy);
            } else {
                node.others.push(strategy);
            }
        }
        Ok(node)
    }

    pub fn properties<'py>(&self, fields: &Bound<'py, PyDict>) -> Found<Properties<'py>> {
        let py = fields.py();
        let plain = self.property_map(field(fields, pyo3::intern!(py, "_properties"))?)?;
        let patterns =
            self.property_map(field(fields, pyo3::intern!(py, "_pattern_properties"))?)?;
        let value = field(fields, pyo3::intern!(py, "_required"))?;
        let required = if value.is_none() {
            None
        } else {
            Some(
                value
                    .cast_into_exact::<PySet>()
                    .map_err(|_| Stop::NotMine)?,
            )
        };
        Ok(Properties {
            plain,
            patterns,
            required,
        })
    }

    fn property_map<'py>(&self, value: Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
        if !value.get_type().is(&self.names.default_dict) {
            return Err(Stop::NotMine);
        }
        value.cast_into::<PyDict>().map_err(|_| Stop::NotMine)
    }
}

impl<'py> Strategy<'py> {
    fn read(value: &Bound<'py, PyAny>, kind: Kind) -> Found<Self> {
        let py = value.py();
        let node = pyo3::intern!(py, "node_class");
        let extra = pyo3::intern!(py, "_extra_keywords");
        let names: &[&Bound<'_, PyString>] = match kind {
            Kind::Number => &[node, extra, pyo3::intern!(py, "_type")],
            Kind::List | Kind::Tuple => &[node, extra, pyo3::intern!(py, "_items")],
            Kind::Object => &[
                node,
                extra,
                pyo3::intern!(py, "_properties"),
                pyo3::intern!(py, "_pattern_properties"),
                pyo3::intern!(py, "_required"),
                pyo3::intern!(py, "_include_empty_required"),
            ],
            _ => &[node, extra],
        };
        let fields = instance_dict(value, names.len())?;
        for (key, _) in fields.iter() {
            if !named(&key, names)? {
                return Err(Stop::NotMine);
            }
        }
        Ok(Self { kind, fields })
    }
}

/// Gets an attribute from a checked instance dictionary.
pub fn field<'py>(
    fields: &Bound<'py, PyDict>,
    name: &Bound<'py, PyString>,
) -> Found<Bound<'py, PyAny>> {
    fields.get_item(name)?.ok_or(Stop::NotMine)
}

fn instance_dict<'py>(value: &Bound<'py, PyAny>, size: usize) -> Found<Bound<'py, PyDict>> {
    let fields = value
        .getattr(pyo3::intern!(value.py(), "__dict__"))?
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    if fields.len() != size {
        return Err(Stop::NotMine);
    }
    Ok(fields)
}

fn named(key: &Bound<'_, PyAny>, names: &[&Bound<'_, PyString>]) -> Found<bool> {
    if names.iter().any(|name| key.is(*name)) {
        return Ok(true);
    }
    let key = key.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    for name in names {
        if key.as_any().eq(*name)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Checks property and keyword keys before lookup or copying.
pub fn string_keys(watch: &mut Watch, map: &Bound<'_, PyDict>) -> Found<()> {
    if map.is_empty() {
        return Ok(());
    }
    for key in map.keys().iter() {
        watch.step()?;
        text(&key)?;
    }
    Ok(())
}
