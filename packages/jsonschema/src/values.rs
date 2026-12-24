//! The Python objects that JSON becomes. Everything else is left to the original code.

use std::cmp::Ordering;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, dict::BoundDictIterator};

use crate::stop::{Found, Stop};

/// Up to here all integers are also exact as floats.
const EXACT: i64 = 1 << 53;

/// An object of one of the types that `json.loads` makes.
#[derive(Clone, Copy, Debug)]
pub enum Value<'a, 'py> {
    Null,
    Bool(bool),
    Int,
    Float(f64),
    Text(&'a Bound<'py, PyString>),
    List(&'a Bound<'py, PyList>),
    Dict(&'a Bound<'py, PyDict>),
    Other,
}

/// Tells what an object is.
pub fn look<'a, 'py>(any: &'a Bound<'py, PyAny>) -> Value<'a, 'py> {
    if let Some(value) = text(any) {
        return Value::Text(value);
    }
    if let Some(value) = dict(any) {
        return Value::Dict(value);
    }
    if let Some(value) = list(any) {
        return Value::List(value);
    }
    if any.is_exact_instance_of::<PyInt>() {
        return Value::Int;
    }
    if let Some(value) = truth(any) {
        return Value::Bool(value);
    }
    if any.is_none() {
        return Value::Null;
    }
    float(any).map_or(Value::Other, Value::Float)
}

/// The object as a string, but only if it is exactly one.
pub fn text<'a, 'py>(any: &'a Bound<'py, PyAny>) -> Option<&'a Bound<'py, PyString>> {
    let is_one = any.is_exact_instance_of::<PyString>();
    is_one.then(|| any.cast_exact().ok()).flatten()
}

/// The object as a dictionary, but only if it is exactly one.
pub fn dict<'a, 'py>(any: &'a Bound<'py, PyAny>) -> Option<&'a Bound<'py, PyDict>> {
    let is_one = any.is_exact_instance_of::<PyDict>();
    is_one.then(|| any.cast_exact().ok()).flatten()
}

/// Whether all names in a dictionary are plain strings, so that looking for one runs no code of the program.
pub fn has_plain_names(dict: &Bound<'_, PyDict>) -> bool {
    items(dict).all(|item| item.is_ok_and(|(name, _)| text(&name).is_some()))
}

/// The object as a list, but only if it is exactly one.
pub fn list<'a, 'py>(any: &'a Bound<'py, PyAny>) -> Option<&'a Bound<'py, PyList>> {
    let is_one = any.is_exact_instance_of::<PyList>();
    is_one.then(|| any.cast_exact().ok()).flatten()
}

/// The object as a truth value, but only if it is exactly one.
pub fn truth(any: &Bound<'_, PyAny>) -> Option<bool> {
    let is_one = any.is_exact_instance_of::<PyBool>();
    is_one.then(|| any.is_truthy().ok()).flatten()
}

fn float(any: &Bound<'_, PyAny>) -> Option<f64> {
    let is_one = any.is_exact_instance_of::<PyFloat>();
    is_one.then(|| any.extract().ok()).flatten()
}

/// Stops the work if there is nothing.
pub fn sure<T>(value: Option<T>) -> Found<T> {
    value.ok_or(Stop::Unsure)
}

/// A number the way Rust can handle it.
#[derive(Clone, Copy, Debug)]
pub enum Number {
    Small(i64),
    Real(f64),
    Big,
}

/// The object as a number. Truth values are none here.
pub fn number(any: &Bound<'_, PyAny>) -> Option<Number> {
    match look(any) {
        Value::Int => Some(any.extract().map_or(Number::Big, Number::Small)),
        Value::Float(value) => Some(Number::Real(value)),
        _ => None,
    }
}

/// Compares two numbers. There is no order if one of them is not a number (NaN).
pub fn compare(one: &Bound<'_, PyAny>, two: &Bound<'_, PyAny>) -> Found<Option<Ordering>> {
    let exact = |value: i64| (-EXACT..=EXACT).contains(&value).then_some(value as f64);
    let order = match (sure(number(one))?, sure(number(two))?) {
        (Number::Small(one), Number::Small(two)) => return Ok(Some(one.cmp(&two))),
        (Number::Real(one), Number::Real(two)) => return Ok(one.partial_cmp(&two)),
        (Number::Small(one), Number::Real(two)) => exact(one).map(|one| one.partial_cmp(&two)),
        (Number::Real(one), Number::Small(two)) => exact(two).map(|two| one.partial_cmp(&two)),
        _ => None,
    };
    if let Some(order) = order {
        return Ok(order);
    }
    Ok(if one.lt(two)? {
        Some(Ordering::Less)
    } else if one.gt(two)? {
        Some(Ordering::Greater)
    } else if one.eq(two)? {
        Some(Ordering::Equal)
    } else {
        None
    })
}

/// Compares the size of something with a number.
pub fn compare_size(size: usize, limit: &Bound<'_, PyAny>) -> Found<Option<Ordering>> {
    if let Some(Number::Small(limit)) = number(limit) {
        return Ok(Some(i64::try_from(size).unwrap_or(i64::MAX).cmp(&limit)));
    }
    compare(
        size.into_pyobject(limit.py())
            .map_err(PyErr::from)?
            .as_any(),
        limit,
    )
}

/// The keys and values of a dictionary. Stops the work if somebody changes its size meanwhile.
pub struct Items<'a, 'py> {
    dict: &'a Bound<'py, PyDict>,
    inner: BoundDictIterator<'py>,
    size: usize,
    left: usize,
}

/// Goes through a dictionary.
pub fn items<'a, 'py>(dict: &'a Bound<'py, PyDict>) -> Items<'a, 'py> {
    let size = dict.len();
    Items {
        dict,
        inner: dict.iter(),
        size,
        left: size,
    }
}

impl<'py> Iterator for Items<'_, 'py> {
    type Item = Found<(Bound<'py, PyAny>, Bound<'py, PyAny>)>;

    fn next(&mut self) -> Option<Self::Item> {
        self.left = self.left.checked_sub(1)?;
        if self.dict.len() != self.size {
            self.left = 0;
            return Some(Err(Stop::Unsure));
        }
        self.inner.next().map(Ok)
    }
}

/// Goes through a list, which may change meanwhile.
pub fn elements<'a, 'py>(
    list: &'a Bound<'py, PyList>,
) -> impl Iterator<Item = Bound<'py, PyAny>> + 'a {
    (0..).map_while(|index| list.get_item(index).ok())
}
