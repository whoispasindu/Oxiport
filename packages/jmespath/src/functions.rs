//! The functions of `functions.py`. A wrong call is declined, so that Python raises the error.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyInt, PyList, PyString};

use crate::interpreter::Interpreter;
use crate::kind::{Value, classify, is_plain, same_or_equal};
use crate::stop::{Step, Stop};
use crate::tree::Node;

type Object<'py> = Bound<'py, PyAny>;

/// How many values `to_string` looks at before it leaves the work to Python.
const BUDGET: usize = 10_000_000;

/// An argument of a function: a value, or an expression written with `&`.
pub enum Argument<'a, 'py> {
    Value(Object<'py>),
    Expref(&'a Node<'py>),
}

/// Calls a function of the original.
pub fn call<'py>(
    interpreter: &mut Interpreter<'py>,
    name: &str,
    arguments: &[Argument<'_, 'py>],
) -> Step<Object<'py>> {
    interpreter.check_function(name)?;
    match (name, arguments) {
        ("map", [Argument::Expref(body), Argument::Value(array)]) => map(interpreter, body, array),
        ("sort_by" | "min_by" | "max_by", [Argument::Value(array), Argument::Expref(body)]) => {
            crate::by::call(interpreter, name, array, body)
        }
        ("map" | "sort_by" | "min_by" | "max_by", _) => Err(Stop::Decline),
        _ => {
            let values = arguments
                .iter()
                .map(|argument| match argument {
                    Argument::Value(value) => Ok(value.clone()),
                    Argument::Expref(_) => Err(Stop::Decline),
                })
                .collect::<Step<Vec<_>>>()?;
            apply(interpreter, name, &values)
        }
    }
}

fn map<'py>(
    interpreter: &mut Interpreter<'py>,
    body: &Node<'py>,
    array: &Object<'py>,
) -> Step<Object<'py>> {
    let list = array.cast_exact::<PyList>().map_err(|_| Stop::Decline)?;
    let mut result = Vec::new();
    for element in list {
        interpreter.watch.step(interpreter.py)?;
        result.push(interpreter.visit(body, &element)?);
    }
    interpreter.list(result)
}

fn apply<'py>(
    interpreter: &mut Interpreter<'py>,
    name: &str,
    arguments: &[Object<'py>],
) -> Step<Object<'py>> {
    let py = interpreter.py;
    match (name, arguments) {
        ("not_null", [_, ..]) => Ok(arguments
            .iter()
            .find(|argument| !argument.is_none())
            .cloned()
            .unwrap_or_else(|| py.None().into_bound(py))),
        ("merge", [_, ..]) => merge(py, arguments),
        (_, [only]) => one(interpreter, name, only),
        (_, [first, second]) => two(interpreter, name, first, second),
        _ => Err(Stop::Decline),
    }
}

fn builtin<'py>(py: Python<'py>, name: &str, argument: &Object<'py>) -> Step<Object<'py>> {
    Ok(py
        .import(intern!(py, "builtins"))?
        .call_method1(name, (argument,))?)
}

fn math<'py>(py: Python<'py>, name: &str, argument: &Object<'py>) -> Step<Object<'py>> {
    Ok(py
        .import(intern!(py, "math"))?
        .call_method1(name, (argument,))?)
}

fn none(py: Python<'_>) -> Object<'_> {
    py.None().into_bound(py)
}

fn text<'py>(py: Python<'py>, text: &str) -> Object<'py> {
    PyString::new(py, text).into_any()
}

/// The list of an `array-number` argument, or with `or_text` of an `array-number` or `array-string` one.
fn array<'a, 'py>(
    interpreter: &Interpreter<'py>,
    argument: &'a Object<'py>,
    or_text: bool,
) -> Step<&'a Bound<'py, PyList>> {
    let list = argument.cast_exact::<PyList>().map_err(|_| Stop::Decline)?;
    let mut texts = None;
    for element in list {
        let is_text = match classify(&element, &interpreter.ordered) {
            Value::Number(_) => false,
            Value::Str(_) if or_text => true,
            _ => return Err(Stop::Decline),
        };
        if *texts.get_or_insert(is_text) != is_text {
            return Err(Stop::Decline);
        }
    }
    Ok(list)
}

fn one<'py>(
    interpreter: &mut Interpreter<'py>,
    name: &str,
    argument: &Object<'py>,
) -> Step<Object<'py>> {
    let py = interpreter.py;
    let kind = classify(argument, &interpreter.ordered);
    if matches!(kind, Value::Other) {
        return Err(Stop::Decline);
    }
    match (name, kind) {
        ("abs", Value::Number(number)) => Ok(number.abs()?),
        ("ceil" | "floor", Value::Number(number)) => math(py, name, number),
        ("sum", _) => builtin(py, name, array(interpreter, argument, false)?),
        ("avg", _) => average(py, array(interpreter, argument, false)?),
        ("max" | "min", _) => extreme(py, name, array(interpreter, argument, true)?),
        ("sort", _) => sort(array(interpreter, argument, true)?),
        ("to_array", Value::List(_)) => Ok(argument.clone()),
        ("to_array", _) => interpreter.list(vec![argument.clone()]),
        ("to_string", Value::Str(_)) => Ok(argument.clone()),
        ("to_string", _) => to_string(interpreter, argument),
        ("to_number", Value::Number(_)) => Ok(argument.clone()),
        ("to_number", Value::Str(_)) => to_number(py, argument),
        ("to_number", _) => Ok(none(py)),
        ("length", Value::Str(_) | Value::List(_) | Value::Dict(_) | Value::Ordered(_)) => {
            builtin(py, "len", argument)
        }
        ("reverse", Value::Str(_)) => reverse_text(argument),
        ("reverse", Value::List(list)) => {
            let copy = list.get_slice(0, list.len());
            copy.reverse()?;
            Ok(copy.into_any())
        }
        ("keys" | "values", Value::Dict(dict)) => Ok(if name == "keys" {
            dict.keys()
        } else {
            dict.values()
        }
        .into_any()),
        ("keys" | "values", Value::Ordered(_)) => {
            let view = argument.call_method0(name)?;
            Ok(py.get_type::<PyList>().call1((view,))?)
        }
        ("type", kind) => Ok(text(py, type_name(&kind))),
        _ => Err(Stop::Decline),
    }
}

fn type_name(kind: &Value<'_, '_>) -> &'static str {
    match kind {
        Value::Str(_) => "string",
        Value::Bool(_) => "boolean",
        Value::List(_) => "array",
        Value::Dict(_) | Value::Ordered(_) => "object",
        Value::Number(_) => "number",
        Value::None | Value::Other => "null",
    }
}

fn average<'py>(py: Python<'py>, list: &Bound<'py, PyList>) -> Step<Object<'py>> {
    if list.is_empty() {
        return Ok(none(py));
    }
    Ok(builtin(py, "sum", list)?.div(list.len())?)
}

fn extreme<'py>(py: Python<'py>, name: &str, list: &Bound<'py, PyList>) -> Step<Object<'py>> {
    if list.is_empty() {
        return Ok(none(py));
    }
    builtin(py, name, list)
}

fn sort<'py>(list: &Bound<'py, PyList>) -> Step<Object<'py>> {
    let copy = list.get_slice(0, list.len());
    copy.sort()?;
    Ok(copy.into_any())
}

fn reverse_text<'py>(argument: &Object<'py>) -> Step<Object<'py>> {
    let py = argument.py();
    let backwards = py
        .get_type::<pyo3::types::PySlice>()
        .call1((py.None(), py.None(), -1))?;
    Ok(argument.get_item(backwards)?)
}

fn to_string<'py>(interpreter: &Interpreter<'py>, argument: &Object<'py>) -> Step<Object<'py>> {
    let py = interpreter.py;
    let mut budget = BUDGET;
    if !is_plain(argument, &interpreter.ordered, 0, &mut budget) {
        return Err(Stop::Decline);
    }
    let options = PyDict::new(py);
    options.set_item(intern!(py, "separators"), (",", ":"))?;
    options.set_item(intern!(py, "default"), py.get_type::<PyString>())?;
    let json = py.import(intern!(py, "json"))?;
    Ok(json.call_method(intern!(py, "dumps"), (argument,), Some(&options))?)
}

/// `int(argument)`, then `float(argument)`, then nothing.
fn to_number<'py>(py: Python<'py>, argument: &Object<'py>) -> Step<Object<'py>> {
    for number in [py.get_type::<PyInt>(), py.get_type::<PyFloat>()] {
        match number.call1((argument,)) {
            Ok(found) => return Ok(found),
            Err(error) if error.is_instance_of::<pyo3::exceptions::PyValueError>(py) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(none(py))
}

fn two<'py>(
    interpreter: &mut Interpreter<'py>,
    name: &str,
    first: &Object<'py>,
    second: &Object<'py>,
) -> Step<Object<'py>> {
    let ordered = &interpreter.ordered;
    match (name, classify(first, ordered), classify(second, ordered)) {
        ("contains", Value::Str(_), Value::Str(_)) => {
            boolean(interpreter.py, first.contains(second)?)
        }
        ("contains", Value::List(_), Value::Other) => Err(Stop::Decline),
        ("contains", Value::List(list), _) => {
            for element in list {
                if same_or_equal(&element, second, ordered, 0)? {
                    return boolean(interpreter.py, true);
                }
            }
            boolean(interpreter.py, false)
        }
        ("starts_with", Value::Str(_), Value::Str(_)) => {
            Ok(first.call_method1(intern!(interpreter.py, "startswith"), (second,))?)
        }
        ("ends_with", Value::Str(_), Value::Str(_)) => {
            Ok(first.call_method1(intern!(interpreter.py, "endswith"), (second,))?)
        }
        ("join", Value::Str(_), Value::List(list)) => {
            if !list
                .iter()
                .all(|item| item.is_exact_instance_of::<PyString>())
            {
                return Err(Stop::Decline);
            }
            Ok(first.call_method1(intern!(interpreter.py, "join"), (list,))?)
        }
        _ => Err(Stop::Decline),
    }
}

fn boolean(py: Python<'_>, flag: bool) -> Step<Object<'_>> {
    Ok(flag
        .into_pyobject(py)
        .map_err(PyErr::from)?
        .to_owned()
        .into_any())
}

fn merge<'py>(py: Python<'py>, arguments: &[Object<'py>]) -> Step<Object<'py>> {
    let merged = PyDict::new(py);
    for argument in arguments {
        let dict = argument.cast_exact::<PyDict>().map_err(|_| Stop::Decline)?;
        merged.update(dict.as_mapping())?;
    }
    Ok(merged.into_any())
}
