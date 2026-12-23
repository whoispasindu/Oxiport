//! The word list a lorem call draws from.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyList, PyString, PyTuple, PyType};

use crate::rng::Rng;

/// A list of words that is not empty.
pub struct Pool<'py> {
    given: Bound<'py, PyAny>,
    items: Bound<'py, PyAny>,
    len: usize,
}

pub fn ordered_dict(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    static CLASS: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    if let Some(class) = CLASS.get(py) {
        return Ok(class.bind(py));
    }
    let class = py
        .import("collections")?
        .getattr("OrderedDict")?
        .cast_into::<PyType>()?;
    let _ = CLASS.set(py, class.unbind());
    ordered_dict(py)
}

/// An attribute in the dictionary of the object itself.
pub fn own<'py>(
    object: &Bound<'py, PyAny>,
    name: &Bound<'py, PyString>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let own = object.getattr(intern!(object.py(), "__dict__"))?;
    match own.cast_exact::<PyDict>() {
        Ok(own) => own.get_item(name),
        Err(_) => Ok(None),
    }
}

/// Whether the value is of a common type that computes nothing when it is an attribute of a class.
fn is_common(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(value.is_exact_instance_of::<PyTuple>()
        || value.is_exact_instance_of::<PyString>()
        || value.is_exact_instance_of::<PyList>()
        || value.is_exact_instance_of::<PyBool>()
        || value.get_type().is(ordered_dict(value.py())?))
}

/// An attribute that is simply stored, so that reading it runs no code. `None` for all others.
pub fn stored<'py>(
    object: &Bound<'py, PyAny>,
    name: &Bound<'py, PyString>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = object.py();
    let of_class = object.get_type().getattr_opt(name)?;
    if let Some(value) = &of_class
        && !is_common(value)?
        && value.get_type().hasattr(intern!(py, "__get__"))?
    {
        return Ok(None);
    }
    Ok(own(object, name)?.or(of_class))
}

impl<'py> Pool<'py> {
    /// The words of `ext_word_list` or else of the provider, or `None` to leave the call to Python.
    pub fn of(
        provider: &Bound<'py, PyAny>,
        ext_word_list: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Self>> {
        let py = provider.py();
        let mut items = if ext_word_list.is_none() {
            match stored(provider, intern!(py, "word_list"))? {
                Some(words) => words,
                None => return Ok(None),
            }
        } else {
            ext_word_list.clone()
        };
        if items.is_exact_instance_of::<PyDict>() || items.get_type().is(ordered_dict(py)?) {
            let keys = items.try_iter()?.collect::<PyResult<Vec<_>>>()?;
            items = PyList::new(py, keys)?.into_any();
        }
        if !items.is_exact_instance_of::<PyList>() && !items.is_exact_instance_of::<PyTuple>() {
            return Ok(None);
        }
        let len = items.len()?;
        Ok((len > 0).then_some(Pool {
            given: ext_word_list.clone(),
            items,
            len,
        }))
    }

    /// The `ext_word_list` of the call.
    pub fn given(&self) -> &Bound<'py, PyAny> {
        &self.given
    }

    fn item(&self, index: usize) -> PyResult<Bound<'py, PyAny>> {
        match self.items.cast_exact::<PyTuple>() {
            Ok(tuple) => tuple.get_item(index),
            Err(_) => self.items.get_item(index),
        }
    }

    /// One word, as `random.choice` draws it.
    pub fn one(&self, rng: &Rng<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.item(rng.choice_index(self.len)?)
    }

    /// `count` words: `random.choice` for one, `random.choices` for any other number.
    pub fn take(&self, rng: &Rng<'py>, count: usize) -> PyResult<Bound<'py, PyList>> {
        let py = rng.py();
        if count == 1 {
            return PyList::new(py, [self.one(rng)?]);
        }
        let drawn = PyList::empty(py);
        for _ in 0..count {
            drawn.append(self.item(rng.choices_index(self.len)?)?)?;
            py.check_signals()?;
        }
        Ok(drawn)
    }
}
