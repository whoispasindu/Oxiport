//! Writes a checked shape to the original Python objects.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyTuple, PyType};

use crate::fit::Change;
use crate::names::Kind;
use crate::shape::{ObjectShape, Prop, Shape};
use crate::tree::Access;

/// Applies writes to existing objects and creates their new children.
pub fn run(access: &mut Access<'_>, changes: Vec<Change<'_, '_>>) -> PyResult<()> {
    for change in changes {
        access.watch.step()?;
        match change {
            Change::Append(active, class, kind, shape) => {
                append(access, &active, &class, kind, shape)?
            }
            Change::Float(fields) => {
                let py = fields.py();
                fields.set_item(pyo3::intern!(py, "_type"), pyo3::intern!(py, "number"))?;
            }
            Change::Property(map, class, prop) => property(access, &map, &class, prop)?,
            Change::Required(fields, old, shape) => required(access, &fields, old, shape)?,
        }
    }
    Ok(())
}

fn allocate<'py>(
    access: &Access<'_>,
    class: &Bound<'py, PyType>,
) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyDict>)> {
    let py = class.py();
    let instance = access.names.allocate.bind(py).call1((class,))?;
    let fields = instance
        .getattr(pyo3::intern!(py, "__dict__"))?
        .cast_into::<PyDict>()?;
    Ok((instance, fields))
}

fn node<'py>(
    access: &mut Access<'_>,
    class: &Bound<'py, PyType>,
    shape: Option<&Shape<'py>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = class.py();
    let (node, fields) = allocate(access, class)?;
    let active = PyList::empty(py);
    fields.set_item(pyo3::intern!(py, "_active_strategies"), &active)?;
    if let Some(shape) = shape {
        for kind in shape.kinds() {
            append(access, &active, class, kind, shape)?;
        }
    }
    Ok(node)
}

fn append<'py>(
    access: &mut Access<'_>,
    active: &Bound<'py, PyList>,
    class: &Bound<'py, PyType>,
    kind: Kind,
    shape: &Shape<'py>,
) -> PyResult<()> {
    access.watch.step()?;
    let py = class.py();
    let (strategy, fields) = allocate(access, access.names.class(py, kind))?;
    fields.set_item(pyo3::intern!(py, "node_class"), class)?;
    fields.set_item(pyo3::intern!(py, "_extra_keywords"), PyDict::new(py))?;
    match kind {
        Kind::Number => {
            let number = if shape.float_seen {
                pyo3::intern!(py, "number")
            } else {
                pyo3::intern!(py, "integer")
            };
            fields.set_item(pyo3::intern!(py, "_type"), number)?;
        }
        Kind::List => {
            fields.set_item(
                pyo3::intern!(py, "_items"),
                node(access, class, shape.list.as_deref())?,
            )?;
        }
        Kind::Object => {
            if let Some(shape) = &shape.object {
                object(access, &fields, class, shape)?;
            }
        }
        _ => {}
    }
    active.append(strategy)
}

fn property<'py>(
    access: &mut Access<'_>,
    map: &Bound<'py, PyDict>,
    class: &Bound<'py, PyType>,
    prop: &Prop<'py>,
) -> PyResult<()> {
    access.watch.step()?;
    map.set_item(&prop.key, node(access, class, Some(&prop.shape))?)
}

fn object<'py>(
    access: &mut Access<'_>,
    fields: &Bound<'py, PyDict>,
    class: &Bound<'py, PyType>,
    shape: &ObjectShape<'py>,
) -> PyResult<()> {
    let py = fields.py();
    let factory = access.names.default_dict.bind(py);
    let plain = factory.call1((class,))?.cast_into::<PyDict>()?;
    fields.set_item(pyo3::intern!(py, "_properties"), &plain)?;
    fields.set_item(
        pyo3::intern!(py, "_pattern_properties"),
        factory.call1((class,))?,
    )?;
    fields.set_item(pyo3::intern!(py, "_required"), py.None())?;
    fields.set_item(pyo3::intern!(py, "_include_empty_required"), false)?;
    for prop in &shape.props {
        property(access, &plain, class, prop)?;
    }
    required(access, fields, None, shape)
}

fn required<'py>(
    access: &mut Access<'_>,
    fields: &Bound<'py, PyDict>,
    mut current: Option<Bound<'py, PySet>>,
    shape: &ObjectShape<'py>,
) -> PyResult<()> {
    let py = fields.py();
    if !shape.has_common_key {
        if let Some(set) = current {
            set.call_method1(
                pyo3::intern!(py, "intersection_update"),
                (PySet::empty(py)?,),
            )?;
        } else {
            fields.set_item(pyo3::intern!(py, "_required"), PySet::empty(py)?)?;
        }
        return Ok(());
    }
    for row in &shape.rows {
        access.watch.step()?;
        let keys = PySet::empty(py)?;
        for entry in row.iter() {
            access.watch.step()?;
            keys.add(entry.cast_into::<PyTuple>()?.get_item(0)?)?;
        }
        if let Some(set) = &current {
            set.call_method1(pyo3::intern!(py, "intersection_update"), (&keys,))?;
        } else {
            fields.set_item(pyo3::intern!(py, "_required"), &keys)?;
            current = Some(keys);
        }
        if current.as_ref().is_some_and(PySetMethods::is_empty) {
            break;
        }
    }
    Ok(())
}
