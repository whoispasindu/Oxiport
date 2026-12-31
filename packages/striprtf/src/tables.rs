//! Lookup tables loaded from Python and checked against live dicts.

use std::collections::{HashMap, HashSet};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFrozenSet, PyInt, PyString};

use crate::stop::{Found, Stop};

/// Pure Rust copies of the module lookup tables for GIL-free parsing.
#[derive(Debug)]
pub struct RustTables {
    pub destinations: HashSet<String>,
    pub specialchars: HashMap<String, String>,
    pub sectionchars: HashSet<String>,
    pub charset_map: HashMap<i64, String>,
}

/// Live Python references plus pure Rust copies of the module tables.
#[derive(Debug)]
pub struct Tables {
    pub rust: RustTables,
    specialchars_live: Py<PyAny>,
    specialchars_saved: Py<PyAny>,
    sectionchars_live: Py<PyAny>,
    sectionchars_saved: Py<PyAny>,
    charset_map_live: Py<PyAny>,
    charset_map_saved: Py<PyAny>,
    codecs: Py<PyAny>,
}

impl Tables {
    /// Reads the original module tables and keeps copies to detect mutations.
    pub fn new(module: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = module.py();
        let destinations_obj = module.getattr(pyo3::intern!(py, "destinations"))?;
        let specialchars_obj = module.getattr(pyo3::intern!(py, "specialchars"))?;
        let sectionchars_obj = module.getattr(pyo3::intern!(py, "sectionchars"))?;
        let charset_map_obj = module.getattr(pyo3::intern!(py, "charset_map"))?;
        let codecs = module.getattr(pyo3::intern!(py, "codecs"))?.unbind();

        let rust = RustTables {
            destinations: load_string_set(destinations_obj.cast::<PyFrozenSet>()?)?,
            specialchars: load_string_map(specialchars_obj.cast::<PyDict>()?)?,
            sectionchars: load_key_set(sectionchars_obj.cast::<PyDict>()?)?,
            charset_map: load_charset_map(charset_map_obj.cast::<PyDict>()?)?,
        };

        let copy = pyo3::intern!(py, "copy");
        Ok(Self {
            rust,
            specialchars_saved: specialchars_obj.call_method0(copy)?.unbind(),
            specialchars_live: specialchars_obj.unbind(),
            sectionchars_saved: sectionchars_obj.call_method0(copy)?.unbind(),
            sectionchars_live: sectionchars_obj.unbind(),
            charset_map_saved: charset_map_obj.call_method0(copy)?.unbind(),
            charset_map_live: charset_map_obj.unbind(),
            codecs,
        })
    }

    /// Declines if any mutable lookup dict has been changed in place.
    pub fn unchanged(&self, py: Python<'_>) -> Found<()> {
        let pairs = [
            (&self.specialchars_live, &self.specialchars_saved),
            (&self.sectionchars_live, &self.sectionchars_saved),
            (&self.charset_map_live, &self.charset_map_saved),
        ];
        for (live, saved) in pairs {
            if !matches!(live.bind(py).eq(saved.bind(py)), Ok(true)) {
                return Err(Stop::NotMine);
            }
        }
        Ok(())
    }

    /// Returns the watched `codecs` module.
    pub fn codecs<'py>(&self, py: Python<'py>) -> &Bound<'py, PyAny> {
        self.codecs.bind(py)
    }

    /// Visits all held Python references for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.specialchars_live)?;
        visit.call(&self.specialchars_saved)?;
        visit.call(&self.sectionchars_live)?;
        visit.call(&self.sectionchars_saved)?;
        visit.call(&self.charset_map_live)?;
        visit.call(&self.charset_map_saved)?;
        visit.call(&self.codecs)
    }
}

fn load_string_set(set: &Bound<'_, PyFrozenSet>) -> PyResult<HashSet<String>> {
    let mut out = HashSet::with_capacity(set.len());
    for item in set.iter() {
        let text = item.cast_exact::<PyString>()?.to_cow()?;
        out.insert(text.into_owned());
    }
    Ok(out)
}

fn load_string_map(dict: &Bound<'_, PyDict>) -> PyResult<HashMap<String, String>> {
    let mut out = HashMap::with_capacity(dict.len());
    for (key, value) in dict.iter() {
        let key_str = key.cast_exact::<PyString>()?.to_cow()?;
        let val_str = value.cast_exact::<PyString>()?.to_cow()?;
        out.insert(key_str.into_owned(), val_str.into_owned());
    }
    Ok(out)
}

fn load_key_set(dict: &Bound<'_, PyDict>) -> PyResult<HashSet<String>> {
    let mut out = HashSet::with_capacity(dict.len());
    for (key, _) in dict.iter() {
        let key_str = key.cast_exact::<PyString>()?.to_cow()?;
        out.insert(key_str.into_owned());
    }
    Ok(out)
}

fn load_charset_map(dict: &Bound<'_, PyDict>) -> PyResult<HashMap<i64, String>> {
    let mut out = HashMap::with_capacity(dict.len());
    for (key, value) in dict.iter() {
        let id = key.cast_exact::<PyInt>()?.extract::<i64>()?;
        let enc = value.cast_exact::<PyString>()?.to_cow()?;
        out.insert(id, enc.into_owned());
    }
    Ok(out)
}
