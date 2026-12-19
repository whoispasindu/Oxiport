//! Runs a language's `words` function in place of a Python method.

use pyo3::exceptions::PyKeyError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyInt, PyString, PyType};

use crate::words::{self, Words};

/// Writes whole numbers for the converters of one class.
///
/// It refuses converters of other classes, and converters whose methods were replaced.
#[pyclass(frozen, module = "oxiport_num2words._core")]
pub struct Speller {
    words: Words,
    class: Py<PyType>,
    methods: Vec<(Py<PyString>, Py<PyAny>)>,
    has_cards: bool,
}

impl Speller {
    fn is_unchanged(&self, converter: &Bound<'_, PyAny>) -> PyResult<bool> {
        let py = converter.py();
        let class = converter.get_type();
        if !self.class.is(&class) {
            return Ok(false);
        }
        let attributes = converter.getattr(intern!(py, "__dict__"))?;
        let attributes = attributes.cast::<PyDict>()?;
        for (name, method) in &self.methods {
            let name = name.bind(py);
            let is_original = class.getattr(name).is_ok_and(|now| now.is(method));
            if attributes.contains(name)? || !is_original {
                return Ok(false);
            }
        }
        if !self.has_cards {
            return Ok(true);
        }
        let (Some(title), Some(cards)) = (
            attributes.get_item(intern!(py, "is_title"))?,
            attributes.get_item(intern!(py, "cards"))?,
        ) else {
            return Ok(false);
        };
        let compiled = cards.getattr_opt(intern!(py, "compiled"))?;
        let is_untouched = compiled.is_some_and(|compiled| compiled.is(PyBool::new(py, false)));
        Ok(is_untouched && title.is_truthy().is_ok_and(|is_title| !is_title))
    }
}

fn read_number(number: &Bound<'_, PyAny>) -> Option<u128> {
    let number = number.cast_exact::<PyInt>().ok()?;
    match number.extract::<i64>() {
        Ok(number) => number.try_into().ok(),
        Err(_) => number.extract().ok(),
    }
}

#[pymethods]
impl Speller {
    /// `methods` are the names of the methods whose result the language's function copies.
    ///
    /// With `has_cards`, the number words in the `cards` of a converter must be untouched too.
    #[new]
    fn new(
        language: &str,
        class: &Bound<'_, PyType>,
        methods: Vec<Bound<'_, PyString>>,
        has_cards: bool,
    ) -> PyResult<Self> {
        let words =
            words::find(language).ok_or_else(|| PyKeyError::new_err(language.to_owned()))?;
        let methods = methods
            .into_iter()
            .map(|name| {
                let method = class.getattr(&name)?.unbind();
                Ok((name.unbind(), method))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            words,
            class: class.clone().unbind(),
            methods,
            has_cards,
        })
    }

    /// Returns the words for `number`, or `None` when the Python method has to write them.
    #[pyo3(signature = (converter, number, variant, /))]
    fn __call__(
        &self,
        converter: &Bound<'_, PyAny>,
        number: &Bound<'_, PyAny>,
        variant: u8,
    ) -> PyResult<Option<String>> {
        let Some(number) = read_number(number) else {
            return Ok(None);
        };
        if !self.is_unchanged(converter)? {
            return Ok(None);
        }
        Ok((self.words)(number, variant))
    }
}
