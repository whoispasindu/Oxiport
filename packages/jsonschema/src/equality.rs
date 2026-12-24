//! Whether two values are the same for JSON Schema: `equal` and `uniq` of the original.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use crate::stop::{Found, Stop, Watch};
use crate::values::{Number, Value, compare, elements, has_plain_names, items, look, number, sure};

/// How deep values may be nested.
const DEEPEST: usize = 40;

/// Does what `equal` does.
pub fn equal(watch: &mut Watch, one: &Bound<'_, PyAny>, two: &Bound<'_, PyAny>) -> Found<bool> {
    equal_inside(watch, one, two, 0)
}

fn equal_inside(
    watch: &mut Watch,
    one: &Bound<'_, PyAny>,
    two: &Bound<'_, PyAny>,
    depth: usize,
) -> Found<bool> {
    watch.step(one.py())?;
    if one.is(two) {
        return Ok(true);
    }
    match (look(one), look(two)) {
        (Value::Other, _) | (_, Value::Other) => Err(Stop::Unsure),
        (Value::Text(one), Value::Text(two)) => Ok(one.as_any().eq(two)?),
        (Value::List(one), Value::List(two)) => same_elements(watch, one, two, depth),
        (Value::Dict(one), Value::Dict(two)) => same_items(watch, one, two, depth),
        (Value::Int | Value::Float(_), Value::Int | Value::Float(_)) => {
            Ok(compare(one, two)?.is_some_and(|it| it.is_eq()))
        }
        _ => Ok(false),
    }
}

fn check_depth(depth: usize) -> Found<()> {
    sure((depth < DEEPEST).then_some(()))
}

fn same_elements(
    watch: &mut Watch,
    one: &Bound<'_, PyList>,
    two: &Bound<'_, PyList>,
    depth: usize,
) -> Found<bool> {
    check_depth(depth)?;
    if one.len() != two.len() {
        return Ok(false);
    }
    for (one, two) in elements(one).zip(elements(two)) {
        if !equal_inside(watch, &one, &two, depth + 1)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn same_items(
    watch: &mut Watch,
    one: &Bound<'_, PyDict>,
    two: &Bound<'_, PyDict>,
    depth: usize,
) -> Found<bool> {
    check_depth(depth)?;
    if one.len() != two.len() {
        return Ok(false);
    }
    sure((has_plain_names(one) && has_plain_names(two)).then_some(()))?;
    for item in items(one) {
        let (key, value) = item?;
        let is_same = match two.get_item(key)? {
            Some(other) => equal_inside(watch, &value, &other, depth + 1)?,
            None => false,
        };
        if !is_same {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Which way the original goes to look for equal elements.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// It sorts strings, which finds all equal ones.
    Texts,
    /// It sorts numbers or arrays and looks at neighbours only.
    Neighbours,
    /// It can not sort them and compares each with each.
    Pairs,
}

fn way(list: &Bound<'_, PyList>) -> Found<Way> {
    let mut found = None;
    for element in elements(list) {
        let group = match look(&element) {
            Value::Text(_) => 0,
            Value::Int | Value::Float(_) => 1,
            Value::List(_) => 2,
            Value::Null | Value::Bool(_) | Value::Dict(_) => return all_known(list),
            Value::Other => return Err(Stop::Unsure),
        };
        if *found.get_or_insert(group) != group {
            return all_known(list);
        }
    }
    Ok(if found == Some(0) {
        Way::Texts
    } else {
        Way::Neighbours
    })
}

fn all_known(list: &Bound<'_, PyList>) -> Found<Way> {
    let is_known = elements(list).all(|element| !matches!(look(&element), Value::Other));
    sure(is_known.then_some(Way::Pairs))
}

/// Does what `uniq` does.
pub fn is_unique(watch: &mut Watch, list: &Bound<'_, PyList>) -> Found<bool> {
    if list.len() < 2 {
        return elements(list)
            .all(|element| !matches!(look(&element), Value::Other))
            .then_some(true)
            .ok_or(Stop::Unsure);
    }
    if way(list)? != Way::Neighbours {
        return has_no_pair(watch, list);
    }
    let copy = list.get_slice(0, list.len());
    match copy.sort() {
        Ok(()) => has_no_equal_neighbours(watch, &copy),
        Err(error) if error.is_instance_of::<pyo3::exceptions::PyTypeError>(list.py()) => {
            has_no_pair(watch, list)
        }
        Err(error) => Err(error.into()),
    }
}

fn has_no_equal_neighbours(watch: &mut Watch, list: &Bound<'_, PyList>) -> Found<bool> {
    for (one, two) in elements(list).zip(elements(list).skip(1)) {
        if equal(watch, &one, &two)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn has_no_pair(watch: &mut Watch, list: &Bound<'_, PyList>) -> Found<bool> {
    if let Some(is_unique) = are_texts_unique(watch, list)? {
        return Ok(is_unique);
    }
    let mut seen: HashMap<u64, Vec<Bound<'_, PyAny>>> = HashMap::new();
    for element in elements(list) {
        let mut hasher = DefaultHasher::new();
        add_to_hash(watch, &element, &mut hasher, 0)?;
        let others = seen.entry(hasher.finish()).or_default();
        for other in others.iter() {
            if equal(watch, other, &element)? {
                return Ok(false);
            }
        }
        others.push(element);
    }
    Ok(true)
}

/// The answer for a list that has only strings.
fn are_texts_unique(watch: &mut Watch, list: &Bound<'_, PyList>) -> Found<Option<bool>> {
    let mut seen = HashSet::with_capacity(list.len().min(1024));
    let found: Vec<_> = elements(list).collect();
    for element in &found {
        let Value::Text(text) = look(element) else {
            return Ok(None);
        };
        watch.step(list.py())?;
        if !seen.insert(text.to_cow()?) {
            return Ok(Some(false));
        }
    }
    Ok(Some(true))
}

/// Hashes a value so that equal values have the same hash.
fn add_to_hash(
    watch: &mut Watch,
    value: &Bound<'_, PyAny>,
    hasher: &mut DefaultHasher,
    depth: usize,
) -> Found<()> {
    watch.step(value.py())?;
    check_depth(depth)?;
    match look(value) {
        Value::Null => 0_u8.hash(hasher),
        Value::Bool(value) => (1_u8, value).hash(hasher),
        Value::Int | Value::Float(_) => match number(value) {
            Some(Number::Real(value)) if value.is_nan() => 2_u8.hash(hasher),
            _ => (3_u8, value.hash()?).hash(hasher),
        },
        Value::Text(text) => (4_u8, text.hash()?).hash(hasher),
        Value::List(list) => {
            (5_u8, list.len()).hash(hasher);
            for element in elements(list) {
                add_to_hash(watch, &element, hasher, depth + 1)?;
            }
        }
        Value::Dict(dict) => {
            sure(has_plain_names(dict).then_some(()))?;
            let mut sum = 0_u64;
            for item in items(dict) {
                let (key, value) = item?;
                let mut inner = DefaultHasher::new();
                key.hash()?.hash(&mut inner);
                add_to_hash(watch, &value, &mut inner, depth + 1)?;
                sum = sum.wrapping_add(inner.finish());
            }
            (6_u8, dict.len(), sum).hash(hasher);
        }
        Value::Other => return Err(Stop::Unsure),
    }
    Ok(())
}
