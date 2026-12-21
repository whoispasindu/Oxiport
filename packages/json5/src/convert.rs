//! Converting parsed JSON5 nodes into Python objects, applying user hooks.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyFloat, PyList, PySet, PyString};

use crate::depth;
use crate::document::Node;
use crate::number::{Kind, Number};
use crate::strings::Str;
use crate::text::value_error;

/// Callbacks and options used when turning parsed nodes into Python objects.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Hooks<'py> {
    /// Optional callable receiving each decoded dict.
    pub object_hook: Option<Bound<'py, PyAny>>,
    /// Optional callable receiving each object's list of `(key, value)` pairs.
    pub object_pairs_hook: Option<Bound<'py, PyAny>>,
    /// Optional callable parsing float literals.
    pub parse_float: Option<Bound<'py, PyAny>>,
    /// Optional callable parsing integer literals (with `base=16` for hex).
    pub parse_int: Option<Bound<'py, PyAny>>,
    /// Optional callable parsing `Infinity`, `-Infinity`, `NaN`, and `-NaN`.
    pub parse_constant: Option<Bound<'py, PyAny>>,
    /// Whether repeated keys in an object are permitted.
    pub allow_duplicate_keys: bool,
}

impl<'py> Hooks<'py> {
    /// Convert `node` to a Python object in left-to-right order.
    pub fn convert(&self, py: Python<'py>, node: &Node<'_>) -> PyResult<Bound<'py, PyAny>> {
        let _levels = depth::enter(depth::CONTAINER);
        match node {
            Node::Null => Ok(py.None().into_bound(py)),
            Node::Bool(value) => Ok(PyBool::new(py, *value).to_owned().into_any()),
            Node::Number(num) => self.convert_number(py, num),
            Node::Str(text) => Ok(text.to_py(py)?.into_any()),
            Node::Array(items) => self.convert_array(py, items),
            Node::Object(entries) => self.convert_object(py, entries),
        }
    }

    fn convert_number(&self, py: Python<'py>, num: &Number<'_>) -> PyResult<Bound<'py, PyAny>> {
        let text = num.text.as_ref();
        match num.kind {
            Kind::Int => match &self.parse_int {
                Some(hook) => hook.call1((text,)),
                None => parse_int_fast(py, text),
            },
            Kind::Hex => match &self.parse_int {
                Some(hook) => call_hex(py, hook, text),
                None => parse_hex_fast(py, text),
            },
            Kind::Float => match &self.parse_float {
                Some(hook) => hook.call1((text,)),
                None => parse_float_fast(py, text),
            },
            Kind::Constant => match &self.parse_constant {
                Some(hook) => hook.call1((text,)),
                None => Ok(PyFloat::new(py, parse_constant(text)).into_any()),
            },
        }
    }

    fn convert_array(&self, py: Python<'py>, items: &[Node<'_>]) -> PyResult<Bound<'py, PyAny>> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            out.push(self.convert(py, item)?);
        }
        Ok(PyList::new(py, out)?.into_any())
    }

    fn convert_object(
        &self,
        py: Python<'py>,
        entries: &[(Str<'_>, Node<'_>)],
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut pairs = Vec::with_capacity(entries.len());
        for (key, value) in entries {
            let val = self.convert(py, value)?;
            pairs.push((key.to_py(py)?, val));
        }
        if !self.allow_duplicate_keys {
            check_duplicates(py, &pairs)?;
        }
        if let Some(hook) = &self.object_pairs_hook {
            let list = PyList::new(py, pairs)?;
            return hook.call1((list,));
        }
        let dict = PyDict::new(py);
        for (key, value) in pairs {
            dict.set_item(key, value)?;
        }
        match &self.object_hook {
            Some(hook) => hook.call1((dict,)),
            None => Ok(dict.into_any()),
        }
    }
}

fn parse_int_fast<'py>(py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyAny>> {
    if let Ok(value) = text.parse::<i64>() {
        return Ok(value.into_pyobject(py)?.into_any());
    }
    py_int(py)?.call1((text,))
}

fn parse_hex_fast<'py>(py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyAny>> {
    let parsed = if let Some(digits) = text.strip_prefix("0x") {
        i64::from_str_radix(digits, 16).ok()
    } else if let Some(digits) = text.strip_prefix("-0x") {
        i64::from_str_radix(digits, 16)
            .ok()
            .and_then(i64::checked_neg)
    } else {
        None
    };
    if let Some(value) = parsed {
        return Ok(value.into_pyobject(py)?.into_any());
    }
    call_hex(py, &py_int(py)?, text)
}

fn parse_float_fast<'py>(py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyAny>> {
    if let Ok(value) = text.parse::<f64>() {
        return Ok(PyFloat::new(py, value).into_any());
    }
    py_float(py)?.call1((text,))
}

fn parse_constant(text: &str) -> f64 {
    match text {
        "Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        "-NaN" => f64::NAN.copysign(-1.0),
        _ => f64::NAN.copysign(1.0),
    }
}

fn call_hex<'py>(
    py: Python<'py>,
    func: &Bound<'py, PyAny>,
    text: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let kwargs = PyDict::new(py);
    kwargs.set_item("base", 16)?;
    func.call((text,), Some(&kwargs))
}

fn check_duplicates<'py>(
    py: Python<'py>,
    pairs: &[(Bound<'py, PyString>, Bound<'py, PyAny>)],
) -> PyResult<()> {
    let seen = PySet::empty(py)?;
    for (key, _) in pairs {
        if seen.contains(key)? {
            return Err(value_error("Duplicate key \"", key, "\" found in object")?);
        }
        seen.add(key)?;
    }
    Ok(())
}

fn py_int(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static INT: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    Ok(INT.import(py, "builtins", "int")?.clone())
}

fn py_float(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static FLOAT: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    Ok(FLOAT.import(py, "builtins", "float")?.clone())
}
