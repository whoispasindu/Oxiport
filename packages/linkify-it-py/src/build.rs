//! Makes `Match` objects.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::instance::Instance;
use crate::scan::classes::fold;
use crate::scan::{Candidate, Name};
use crate::stop::{Found, Stop};

/// Makes the objects of one call.
pub struct Builder<'a, 'l, 'py> {
    pub instance: &'a Instance<'l, 'py>,
    pub text: &'a Bound<'py, PyString>,
    pub chars: &'a [char],
    /// `object.__new__` and the arguments that make a `Match`.
    pub new: &'a Bound<'py, PyAny>,
    pub class: &'a Bound<'py, PyAny>,
    /// Whether nothing is changed that making a `Match` uses. Once it is, Python makes the rest.
    pub is_here: bool,
}

impl<'py> Builder<'_, '_, 'py> {
    fn slice(&self, start: usize, end: usize) -> Found<Bound<'py, PyString>> {
        let py = self.text.py();
        if start == 0 && end == self.text.len()? {
            return Ok(self.text.clone());
        }
        let found = self.chars.get(start..end).ok_or(Stop::NotMine)?;
        Ok(PyString::new(py, &found.iter().collect::<String>()))
    }

    fn schema(&self, name: Name) -> Found<Bound<'py, PyString>> {
        let py = self.text.py();
        match name {
            Name::Found(start, end) => self.slice(start, end),
            Name::Mail => Ok(pyo3::intern!(py, "mailto:").clone()),
            Name::None => Ok(pyo3::intern!(py, "").clone()),
        }
    }

    /// Whether the normalizer of this schema is the one of the library.
    fn is_default(&self, schema: &Bound<'py, PyString>) -> Found<bool> {
        let py = schema.py();
        let Some(entry) = self.instance.compiled(schema)? else {
            return Ok(false);
        };
        let entry: Bound<'py, PyDict> = entry;
        let Some(normalize) = entry.get_item(pyo3::intern!(py, "normalize"))? else {
            return Ok(false);
        };
        self.instance.is_default_normalizer(&normalize)
    }

    /// `Match.__init__` and `LinkifyIt.normalize`.
    fn make_here(
        &self,
        schema: Bound<'py, PyString>,
        candidate: Candidate,
    ) -> Found<Bound<'py, PyAny>> {
        let py = self.text.py();
        let Candidate { index, last, .. } = candidate;
        let raw = self.slice(index, last)?;
        let url = {
            let name = schema.to_cow().map_err(|_| Stop::NotMine)?;
            let found = self.chars.get(index..last).ok_or(Stop::NotMine)?;
            let has_mailto = || found.iter().map(|&c| fold(c)).take(7).eq("mailto:".chars());
            match &*name {
                "" => PyString::new(py, &format!("http://{}", raw.to_cow()?)),
                "mailto:" if !has_mailto() => {
                    PyString::new(py, &format!("mailto:{}", raw.to_cow()?))
                }
                _ => raw.clone(),
            }
        };
        let made = self.new.call1((self.class,))?;
        made.setattr(pyo3::intern!(py, "schema"), schema)?;
        made.setattr(pyo3::intern!(py, "index"), index)?;
        made.setattr(pyo3::intern!(py, "last_index"), last)?;
        made.setattr(pyo3::intern!(py, "raw"), &raw)?;
        made.setattr(pyo3::intern!(py, "text"), &raw)?;
        made.setattr(pyo3::intern!(py, "url"), url)?;
        Ok(made)
    }

    /// `_create_match`.
    pub fn make(&mut self, candidate: Candidate) -> Found<Bound<'py, PyAny>> {
        let py = self.text.py();
        let written = self.schema(candidate.name)?;
        if self.is_here {
            let lower: String = written
                .to_cow()
                .map_err(|_| Stop::NotMine)?
                .chars()
                .flat_map(char::to_lowercase)
                .collect();
            let lower = PyString::new(py, &lower);
            if self.is_default(&lower)? {
                return self.make_here(lower, candidate);
            }
            self.is_here = false;
        }
        let arguments = (self.text, written, candidate.index, candidate.last);
        let method = pyo3::intern!(py, "_create_match");
        Ok(self.instance.me.call_method1(method, arguments)?)
    }
}
