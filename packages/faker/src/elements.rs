//! `random_element`: one element of a list, or of the keys of an `OrderedDict` with weights.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyFloat, PyInt, PyList, PyTuple};

use crate::rng::Rng;
use crate::words::{ordered_dict, stored};

/// What `random_element` gives, or `None` before anything is drawn if Python has to do it.
pub fn draw<'py>(
    rng: &Rng<'py>,
    provider: &Bound<'py, PyAny>,
    elements: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if let Ok(items) = elements.cast_exact::<PyTuple>() {
        return pick(rng, items);
    }
    if let Ok(items) = elements.cast_exact::<PyList>() {
        return match items.len() {
            0 => Ok(None),
            len => items.get_item(rng.choice_index(len)?).map(Some),
        };
    }
    let py = provider.py();
    if !elements.get_type().is(ordered_dict(py)?) {
        return Ok(None);
    }
    let Some(keys) = cached(elements, intern!(py, "_key_cache"))? else {
        return Ok(None);
    };
    let Some(is_weighted) = stored(provider, intern!(py, "__use_weighting__"))? else {
        return Ok(None);
    };
    if !is_weighted.is_truthy()? {
        return pick(rng, &keys);
    }
    let Some(weights) = cached(elements, intern!(py, "_cum_weights_cache"))? else {
        return Ok(None);
    };
    weighted(rng, &keys, &weights)
}

fn cached<'py>(
    elements: &Bound<'py, PyAny>,
    name: &Bound<'py, pyo3::types::PyString>,
) -> PyResult<Option<Bound<'py, PyTuple>>> {
    let value = elements.getattr_opt(name)?;
    Ok(value.and_then(|value| value.cast_into_exact().ok()))
}

/// `random.choice`.
fn pick<'py>(rng: &Rng<'py>, items: &Bound<'py, PyTuple>) -> PyResult<Option<Bound<'py, PyAny>>> {
    match items.len() {
        0 => Ok(None),
        len => items.get_item(rng.choice_index(len)?).map(Some),
    }
}

/// `random.choices` with cumulative weights, for one element.
fn weighted<'py>(
    rng: &Rng<'py>,
    keys: &Bound<'py, PyTuple>,
    weights: &Bound<'py, PyTuple>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(last) = keys.len().checked_sub(1) else {
        return Ok(None);
    };
    if weights.len() != keys.len() {
        return Ok(None);
    }
    let Some(total) = number(&weights.get_item(last)?) else {
        return Ok(None);
    };
    if total <= 0.0 || !total.is_finite() {
        return Ok(None);
    }
    let place = rng.float()? * total;
    let (mut low, mut high) = (0, last);
    while low < high {
        let middle = (low + high) / 2;
        let weight = weights.get_item(middle)?;
        let is_before = match number(&weight) {
            Some(weight) => place < weight,
            None => PyFloat::new(rng.py(), place).lt(weight)?,
        };
        if is_before {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    keys.get_item(low).map(Some)
}

/// The value of a `float`, or of an `int` that a `float` holds exactly.
fn number(value: &Bound<'_, PyAny>) -> Option<f64> {
    const EXACT: i64 = 1 << 53;
    if let Ok(value) = value.cast_exact::<PyFloat>() {
        return Some(value.value());
    }
    let value = value.cast_exact::<PyInt>().ok()?.extract::<i64>().ok()?;
    (-EXACT..=EXACT).contains(&value).then_some(value as f64)
}
