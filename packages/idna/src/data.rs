//! The tables of `idnadata.py` and `uts46data.py`, read from the modules themselves.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyTuple};

use crate::guard::Names;
use crate::stop::{Found, Stop, ensure};

/// Sorted ranges of code points, each as `start << 32 | end`.
#[derive(Debug)]
pub struct Ranges(Vec<u64>);

impl Ranges {
    fn read(table: &Bound<'_, PyDict>, name: &str) -> Found<Self> {
        let value = table.get_item(name)?.ok_or(Stop::NotMine)?;
        Ok(Self(
            value
                .cast_exact::<PyTuple>()
                .map_err(PyErr::from)?
                .extract()?,
        ))
    }

    pub fn contains(&self, character: char) -> bool {
        let code = u64::from(u32::from(character));
        let after = self.0.partition_point(|&range| range >> 32 <= code);
        let range = after.checked_sub(1).and_then(|at| self.0.get(at));
        range.is_some_and(|&range| code < range & 0xffff_ffff)
    }
}

/// The joining type of a code point, as far as the rules tell types apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joining {
    Left,
    Right,
    Dual,
    Transparent,
    Other,
}

/// The tables of `idnadata.py`.
#[derive(Debug)]
pub struct Idna {
    pub pvalid: Ranges,
    pub contextj: Ranges,
    pub contexto: Ranges,
    joining: Vec<(Joining, Ranges)>,
    pub greek: Ranges,
    pub hebrew: Ranges,
    pub hiragana: Ranges,
    pub katakana: Ranges,
    pub han: Ranges,
}

impl Idna {
    pub fn read(
        classes: &Bound<'_, PyDict>,
        joining: &Bound<'_, PyDict>,
        scripts: &Bound<'_, PyDict>,
    ) -> Found<Self> {
        let types = [
            ("L", Joining::Left),
            ("R", Joining::Right),
            ("D", Joining::Dual),
            ("T", Joining::Transparent),
            ("C", Joining::Other),
        ];
        Ok(Self {
            pvalid: Ranges::read(classes, "PVALID")?,
            contextj: Ranges::read(classes, "CONTEXTJ")?,
            contexto: Ranges::read(classes, "CONTEXTO")?,
            joining: types
                .iter()
                .map(|&(name, kind)| Ok((kind, Ranges::read(joining, name)?)))
                .collect::<Found<_>>()?,
            greek: Ranges::read(scripts, "Greek")?,
            hebrew: Ranges::read(scripts, "Hebrew")?,
            hiragana: Ranges::read(scripts, "Hiragana")?,
            katakana: Ranges::read(scripts, "Katakana")?,
            han: Ranges::read(scripts, "Han")?,
        })
    }

    pub fn joining(&self, character: char) -> Option<Joining> {
        let found = self
            .joining
            .iter()
            .find(|(_, ranges)| ranges.contains(character));
        found.map(|&(kind, _)| kind)
    }
}

/// The original keeps another table for the code points before this one.
const OWN_TABLE: u32 = 256;

/// The table of `uts46data.py`.
#[derive(Debug)]
pub struct Uts46 {
    names: Names,
    array: Py<PyAny>,
    statuses: Py<PyBytes>,
    replacements: Py<PyTuple>,
    /// A copy of the array `uts46_starts`, which a program can change in place.
    starts: Vec<u32>,
}

/// What the table says about a code point.
#[derive(Debug)]
pub enum Mapping<'py> {
    Keep,
    Drop,
    Replace(Bound<'py, PyAny>),
}

impl Uts46 {
    pub fn new(module: &Bound<'_, PyDict>) -> Found<Self> {
        let names = Names::new(
            module,
            &["uts46_starts", "uts46_statuses", "uts46_replacements"],
        )?;
        let py = module.py();
        let array = names.value(py, "uts46_starts")?;
        let statuses = names.value(py, "uts46_statuses")?;
        let replacements = names.value(py, "uts46_replacements")?;
        let bytes: Vec<u8> = array.call_method0("tobytes")?.extract()?;
        let (words, rest) = bytes.as_chunks::<4>();
        ensure(rest.is_empty())?;
        let starts = words.iter().map(|&word| u32::from_ne_bytes(word)).collect();
        Ok(Self {
            statuses: statuses.cast_into_exact().map_err(PyErr::from)?.unbind(),
            replacements: replacements
                .cast_into_exact()
                .map_err(PyErr::from)?
                .unbind(),
            array: array.unbind(),
            names,
            starts,
        })
    }

    pub fn check(&self, is_same: &Bound<'_, PyAny>) -> Found<()> {
        self.names.check(is_same)
    }

    /// Makes sure that the range at a place still starts and ends where it did.
    fn check_range(&self, py: Python<'_>, at: usize) -> Found<()> {
        let now = self.array.bind(py);
        ensure(now.len()? == self.starts.len())?;
        for (at, start) in self.starts.iter().enumerate().skip(at).take(2) {
            ensure(now.get_item(at)?.extract::<u32>()? == *start)?;
        }
        Ok(())
    }

    pub fn find<'py>(&self, py: Python<'py>, character: char) -> Found<Mapping<'py>> {
        let code = u32::from(character);
        let after = self.starts.partition_point(|&start| start <= code);
        let at = after.checked_sub(1).ok_or(Stop::NotMine)?;
        if code >= OWN_TABLE {
            self.check_range(py, at)?;
        }
        match self.statuses.bind(py).as_bytes().get(at) {
            Some(b'V' | b'D') => Ok(Mapping::Keep),
            Some(b'I') => Ok(Mapping::Drop),
            Some(b'M') => Ok(Mapping::Replace(self.replacements.bind(py).get_item(at)?)),
            _ => Err(Stop::NotMine),
        }
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.array)?;
        visit.call(&self.statuses)?;
        visit.call(&self.replacements)?;
        self.names.traverse(visit)
    }
}
