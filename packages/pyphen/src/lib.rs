//! Rust core of `oxiport-pyphen`.
//!
//! Functions return `NotImplemented` for input they cannot reproduce exactly, and the Python
//! shim then runs the original algorithm.

mod home;
pub mod patterns;

use std::borrow::Cow;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyString, PyTuple};

use patterns::{Alternative, Patterns};

type Object = Py<PyAny>;

const LONG_WORD: usize = 1000;

fn code_points(word: &Bound<'_, PyString>) -> PyResult<Vec<u32>> {
    let encoding = ("utf-32-le", "surrogatepass");
    let encoded = word.call_method1(intern!(word.py(), "encode"), encoding)?;
    let encoded: &[u8] = encoded.extract()?;
    let (letters, _) = encoded.as_chunks();
    Ok(letters.iter().copied().map(u32::from_le_bytes).collect())
}

fn text<'a>(value: &'a Bound<'_, PyAny>) -> Option<Cow<'a, str>> {
    value.cast::<PyString>().ok()?.to_cow().ok()
}

/// The hyphenation patterns of one dictionary.
#[pyclass(frozen, module = "oxiport_pyphen._core")]
struct Engine {
    patterns: Patterns,
}

fn data_int<'py>(
    class: &Bound<'py, PyAny>,
    value: i64,
    change: Option<(&Alternative, i64)>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = class.py();
    let number = py
        .get_type::<PyInt>()
        .call_method1(intern!(py, "__new__"), (class, value))?;
    let data = change.map(|(alternative, index)| (&alternative.change, index, alternative.cut));
    number.setattr(intern!(py, "data"), data)?;
    Ok(number)
}

#[pymethods]
impl Engine {
    /// The number of letters in the longest pattern.
    #[getter]
    fn longest(&self) -> usize {
        self.patterns.longest()
    }

    /// Returns the hyphenation points of a lowercase word as `class` objects.
    fn positions(
        &self,
        word: &Bound<'_, PyString>,
        longest: &Bound<'_, PyAny>,
        class: &Bound<'_, PyAny>,
    ) -> PyResult<Object> {
        let py = word.py();
        let Ok(longest) = longest.extract() else {
            return Ok(py.NotImplemented());
        };
        let found = match word.to_cow() {
            Ok(word) => {
                let letters = word.chars().map(u32::from);
                if word.len() < LONG_WORD {
                    self.patterns.points(letters, longest)
                } else {
                    py.detach(|| self.patterns.points(letters, longest))
                }
            }
            Err(_) => {
                let letters = code_points(word)?;
                py.detach(|| self.patterns.points(letters.into_iter(), longest))
            }
        };
        let points = PyList::empty(py);
        for point in found {
            points.append(data_int(class, point.position, point.change)?)?;
        }
        Ok(points.into_any().unbind())
    }

    /// Returns the patterns as the dictionary the original builds.
    fn patterns<'py>(&self, class: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
        let py = class.py();
        let dictionary = PyDict::new(py);
        for pattern in self.patterns.iter() {
            let letters = self.patterns.letters(pattern).iter().copied();
            let letters: String = letters.filter_map(char::from_u32).collect();
            let values = (pattern.start..)
                .zip(self.patterns.values(pattern))
                .map(|(step, &value)| match self.patterns.change(pattern, step) {
                    Some(change) if value % 2 == 1 => {
                        data_int(class, i64::from(value), Some(change))
                    }
                    _ => Ok(value.into_pyobject(py)?.into_any()),
                })
                .collect::<PyResult<Vec<_>>>()?;
            dictionary.set_item(letters, (pattern.start, PyTuple::new(py, values)?))?;
        }
        Ok(dictionary)
    }
}

/// Parses the text of a `hyph_*.dic` file, whose first line names its encoding.
#[pyfunction]
fn parse(py: Python<'_>, content: &Bound<'_, PyAny>) -> PyResult<Object> {
    let Some(content) = text(content) else {
        return Ok(py.NotImplemented());
    };
    let Some((_, lines)) = content.split_once('\n') else {
        return Ok(py.NotImplemented());
    };
    match py.detach(|| Patterns::parse(lines)) {
        Some(patterns) => Ok(Py::new(py, Engine { patterns })?.into_any()),
        None => Ok(py.NotImplemented()),
    }
}

#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use super::home::is_home;
    #[pymodule_export]
    use super::{Engine, parse};

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
