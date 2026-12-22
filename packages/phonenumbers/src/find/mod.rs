//! Finding phone numbers in longer texts.

mod grouping;
mod patterns;
mod scan;
mod verify;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::chars;
use crate::metadata::State;
use crate::number::{integer, optional_string, string};
use crate::stop::{Step, Stop, check_original};
use scan::Scan;
use verify::Leniency;

/// A text that is searched for phone numbers.
#[pyclass(frozen, module = "oxiport_phonenumbers._core")]
pub struct Finder {
    source: Py<PyAny>,
    text: Vec<char>,
}

#[pymethods]
impl Finder {
    /// Prepare a text, or return None if the original's code has to search it.
    #[staticmethod]
    fn new(py: Python<'_>, text: &Bound<'_, PyAny>) -> PyResult<Option<Self>> {
        let characters = match string(text) {
            Ok(characters) => characters,
            Err(Stop::Raise(error)) => return Err(error),
            Err(_) => return Ok(None),
        };
        chars::learn(py, &characters)?;
        Ok(Some(Self {
            source: text.clone().unbind(),
            text: characters.chars().collect(),
        }))
    }

    /// Whether this is still the text to search.
    fn is_for(&self, text: &Bound<'_, PyAny>) -> bool {
        text.is(&self.source)
    }

    /// Find the next number, and return the tries that are left with its start, text and object.
    ///
    /// The start is None if there is no number, and the result is None if the original's code has to search.
    fn find<'py>(
        &self,
        py: Python<'py>,
        index: &Bound<'py, PyAny>,
        region: &Bound<'py, PyAny>,
        leniency: &Bound<'py, PyAny>,
        tries: &Bound<'py, PyAny>,
        min_length: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Found<'py>>> {
        match self.search(py, index, region, leniency, tries, min_length) {
            Ok(found) => Ok(Some(found)),
            Err(Stop::Raise(error)) => Err(error),
            Err(_) => Ok(None),
        }
    }
}

type Found<'py> = (
    i64,
    Option<usize>,
    Option<Bound<'py, PyString>>,
    Option<Bound<'py, PyAny>>,
);

impl Finder {
    fn search<'py>(
        &self,
        py: Python<'py>,
        index: &Bound<'py, PyAny>,
        region: &Bound<'py, PyAny>,
        leniency: &Bound<'py, PyAny>,
        tries: &Bound<'py, PyAny>,
        min_length: &Bound<'py, PyAny>,
    ) -> Step<Found<'py>> {
        check_original()?;
        let index = usize::try_from(integer(index)?).map_err(|_| Stop::Decline)?;
        let state = State::current(py)?;
        let region = optional_string(region)?;
        let leniency = Leniency::from_value(integer(leniency)?)?;
        let mut scan = Scan {
            py,
            state: &state,
            text: &self.text,
            region: region.as_deref(),
            leniency,
            tries: integer(tries)?,
        };
        let Some(found) = scan.next(index, integer(min_length)?)? else {
            return Ok((scan.tries, None, None, None));
        };
        let raw: String = found.text.iter().collect();
        Ok((
            scan.tries,
            Some(found.start),
            Some(PyString::new(py, &raw)),
            Some(found.number.build(py, None)?),
        ))
    }
}
