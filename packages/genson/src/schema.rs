//! Builds fresh schema containers from the original strategy state.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PySet, PyTuple};

use crate::names::Kind;
use crate::shape::{depth_limit, text};
use crate::stop::{Found, Stop};
use crate::tree::{Access, Node, Strategy, field, string_keys};

/// Renders a stock node.
pub fn render<'py>(
    access: &mut Access<'_>,
    value: &Bound<'py, PyAny>,
    depth: usize,
) -> Found<Bound<'py, PyDict>> {
    depth_limit(depth)?;
    let node = access.node(value, false)?;
    render_node(access, node, depth)
}

fn render_node<'py>(
    access: &mut Access<'_>,
    node: Node<'py>,
    depth: usize,
) -> Found<Bound<'py, PyDict>> {
    let py = node.active.py();
    if let Some(strategy) = node.single_strategy() {
        return render_single(access, strategy, depth + 1);
    }
    let key = pyo3::intern!(py, "type");
    let types = PySet::empty(py)?;
    let mut schemas = Vec::new();
    for strategy in node.strategies() {
        let schema = render_strategy(access, strategy, depth + 1)?;
        if schema.len() == 1
            && let Some(value) = schema.get_item(key)?
        {
            text(&value)?;
            types.add(value)?;
        } else {
            schemas.push(schema);
        }
    }
    if !types.is_empty() {
        let schema = PyDict::new(py);
        let value = if types.len() == 1 {
            types.iter().next().ok_or(Stop::NotMine)?
        } else {
            access.names.sorted.bind(py).call1((&types,))?
        };
        schema.set_item(key, value)?;
        schemas.insert(0, schema);
    }
    if schemas.len() == 1 {
        return schemas.pop().ok_or(Stop::NotMine);
    }
    let result = PyDict::new(py);
    if !schemas.is_empty() {
        result.set_item(pyo3::intern!(py, "anyOf"), PyList::new(py, schemas)?)?;
    }
    Ok(result)
}

fn render_single<'py>(
    access: &mut Access<'_>,
    strategy: &Strategy<'py>,
    child_depth: usize,
) -> Found<Bound<'py, PyDict>> {
    let schema = render_strategy(access, strategy, child_depth)?;
    let py = schema.py();
    if schema.len() == 1
        && let Some((key, value)) = schema.iter().next()
    {
        let type_key = pyo3::intern!(py, "type");
        if !key.is(type_key) && key.eq(type_key)? {
            let simple = PyDict::new(py);
            simple.set_item(type_key, value)?;
            return Ok(simple);
        }
    }
    Ok(schema)
}

fn render_strategy<'py>(
    access: &mut Access<'_>,
    strategy: &Strategy<'py>,
    child_depth: usize,
) -> Found<Bound<'py, PyDict>> {
    let fields = &strategy.fields;
    let py = fields.py();
    let schema = copy_keywords(access, fields)?;
    let key = pyo3::intern!(py, "type");
    match strategy.kind {
        Kind::Typeless => {
            if let Some(value) = schema.get_item(key)? {
                text(&value)?;
            }
        }
        Kind::Null | Kind::Boolean | Kind::String => {
            let class = access.names.class(py, strategy.kind);
            schema.set_item(key, class.getattr(pyo3::intern!(py, "JS_TYPE"))?)?;
        }
        Kind::Number => {
            let value = field(fields, pyo3::intern!(py, "_type"))?;
            text(&value)?;
            schema.set_item(key, value)?;
        }
        Kind::List | Kind::Tuple => {
            schema.set_item(key, pyo3::intern!(py, "array"))?;
            let items = field(fields, pyo3::intern!(py, "_items"))?;
            if let Some(items) = array_items(access, strategy.kind, &items, child_depth)? {
                schema.set_item(pyo3::intern!(py, "items"), items)?;
            }
        }
        Kind::Object => {
            schema.set_item(key, pyo3::intern!(py, "object"))?;
            object(access, &schema, fields, child_depth)?;
        }
    }
    Ok(schema)
}

fn copy_keywords<'py>(
    access: &mut Access<'_>,
    fields: &Bound<'py, PyDict>,
) -> Found<Bound<'py, PyDict>> {
    let py = fields.py();
    let extra = field(fields, pyo3::intern!(py, "_extra_keywords"))?
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    if extra.is_empty() {
        return Ok(PyDict::new(py));
    }
    string_keys(&mut access.watch, &extra)?;
    Ok(extra.copy()?)
}

fn array_items<'py>(
    access: &mut Access<'_>,
    kind: Kind,
    items: &Bound<'py, PyAny>,
    depth: usize,
) -> Found<Option<Bound<'py, PyAny>>> {
    if kind == Kind::List {
        depth_limit(depth)?;
        let node = access.node(items, false)?;
        if node.active.is_empty() {
            return Ok(None);
        }
        return Ok(Some(render_node(access, node, depth)?.into_any()));
    }
    let items = items.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    if items.is_empty() {
        return Ok(None);
    }
    let mut made = Vec::new();
    for item in items.iter() {
        made.push(render(access, &item, depth)?);
    }
    Ok(Some(PyList::new(items.py(), made)?.into_any()))
}

fn object<'py>(
    access: &mut Access<'_>,
    schema: &Bound<'py, PyDict>,
    fields: &Bound<'py, PyDict>,
    depth: usize,
) -> Found<()> {
    let py = schema.py();
    let maps = access.properties(fields)?;
    for (key, map) in [
        (pyo3::intern!(py, "properties"), maps.plain),
        (pyo3::intern!(py, "patternProperties"), maps.patterns),
    ] {
        if !map.is_empty() {
            schema.set_item(key, properties(access, &map, depth)?)?;
        }
    }
    let include = field(fields, pyo3::intern!(py, "_include_empty_required"))?;
    let include = include
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    if let Some(required) = maps.required {
        if include || !required.is_empty() {
            for key in required.as_any().try_iter()? {
                access.watch.step()?;
                text(&key?)?;
            }
            schema.set_item(
                pyo3::intern!(py, "required"),
                access.names.sorted.bind(py).call1((&required,))?,
            )?;
        }
    } else if include {
        return Err(Stop::NotMine);
    }
    Ok(())
}

fn properties<'py>(
    access: &mut Access<'_>,
    map: &Bound<'py, PyDict>,
    depth: usize,
) -> Found<Bound<'py, PyDict>> {
    let made = PyDict::new(map.py());
    for entry in map.items().iter() {
        let entry = entry.cast_into::<PyTuple>().map_err(|_| Stop::NotMine)?;
        let key = entry.get_item(0)?;
        text(&key)?;
        made.set_item(key, render(access, &entry.get_item(1)?, depth)?)?;
    }
    Ok(made)
}
