//! Which metadata is in use.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PySet};

use super::region::Region;
use crate::stop::{Step, Stop};

const NO_REGION: &str = "001";
const MAX_COUNTRY: usize = 1000;

static CHANGES: AtomicU64 = AtomicU64::new(0);
static CURRENT: Mutex<Option<Arc<State>>> = Mutex::new(None);

/// Convert the metadata again at the next call, because Python code changed it.
#[pyfunction]
pub fn forget() {
    CHANGES.fetch_add(1, Ordering::Relaxed);
}

/// The Python objects that hold the metadata.
struct Holders<'py> {
    util: Bound<'py, PyDict>,
    metadata: Bound<'py, PyAny>,
}

impl<'py> Holders<'py> {
    fn get(py: Python<'py>) -> PyResult<Self> {
        static UTIL: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
        static METADATA: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let util = UTIL.get_or_try_init(py, || {
            let module = py.import("oxiport_phonenumbers.phonenumberutil")?;
            PyResult::Ok(module.dict().unbind())
        })?;
        let metadata =
            METADATA.import(py, "oxiport_phonenumbers.phonemetadata", "PhoneMetadata")?;
        Ok(Self {
            util: util.bind(py).clone(),
            metadata: metadata.clone(),
        })
    }

    fn countries(&self) -> Step<Bound<'py, PyAny>> {
        let name = intern!(self.util.py(), "COUNTRY_CODE_TO_REGION_CODE");
        self.util.get_item(name)?.ok_or(Stop::Decline)
    }

    fn supported(&self) -> Step<Bound<'py, PyAny>> {
        let name = intern!(self.util.py(), "SUPPORTED_REGIONS");
        self.util.get_item(name)?.ok_or(Stop::Decline)
    }

    fn dictionaries(&self) -> PyResult<[Bound<'py, PyAny>; 6]> {
        let py = self.util.py();
        Ok([
            self.metadata.getattr(intern!(py, "_region_metadata"))?,
            self.metadata.getattr(intern!(py, "_region_available"))?,
            self.metadata
                .getattr(intern!(py, "_country_code_metadata"))?,
            self.metadata
                .getattr(intern!(py, "_country_code_available"))?,
            self.metadata
                .getattr(intern!(py, "_short_region_metadata"))?,
            self.metadata
                .getattr(intern!(py, "_short_region_available"))?,
        ])
    }
}

type Lazy = PyOnceLock<Box<Region>>;

/// The regions that share a country code. The first one is the main region.
pub struct Country {
    pub regions: Vec<String>,
    without_region: Lazy,
}

#[derive(Default)]
struct Entry {
    supported: bool,
    region: Lazy,
    short: Lazy,
}

/// The metadata that is in use, converted as far as it was needed.
pub struct State {
    changes: u64,
    countries_from: Py<PyAny>,
    supported_from: Py<PyAny>,
    sizes: (usize, usize),
    dictionaries: [Py<PyAny>; 6],
    countries: Vec<Option<Country>>,
    entries: HashMap<String, Entry>,
}

fn size_of(countries: &Bound<'_, PyAny>, supported: &Bound<'_, PyAny>) -> Step<(usize, usize)> {
    let countries = countries.cast::<PyDict>().map_err(|_| Stop::Decline)?;
    let supported = supported.cast::<PySet>().map_err(|_| Stop::Decline)?;
    Ok((countries.len(), supported.len()))
}

impl State {
    /// The converted metadata, which is made again if a program swapped the Python objects.
    pub fn current(py: Python<'_>) -> Step<Arc<Self>> {
        let holders = Holders::get(py)?;
        let known = CURRENT.try_lock().map_err(|_| Stop::Decline)?.clone();
        if let Some(state) = known
            && state.is_current(&holders)?
        {
            return Ok(state);
        }
        let state = Arc::new(Self::read(&holders)?);
        let old = CURRENT
            .try_lock()
            .map_err(|_| Stop::Decline)?
            .replace(state.clone());
        drop(old);
        Ok(state)
    }

    fn is_current(&self, holders: &Holders<'_>) -> Step<bool> {
        let countries = holders.countries()?;
        let supported = holders.supported()?;
        if self.changes != CHANGES.load(Ordering::Relaxed)
            || !countries.is(&self.countries_from)
            || !supported.is(&self.supported_from)
            || size_of(&countries, &supported)? != self.sizes
        {
            return Ok(false);
        }
        let dictionaries = holders.dictionaries()?;
        Ok(dictionaries
            .iter()
            .zip(&self.dictionaries)
            .all(|(now, before)| now.is(before)))
    }

    fn read(holders: &Holders<'_>) -> Step<Self> {
        let changes = CHANGES.load(Ordering::Relaxed);
        let from = holders.countries()?;
        let supported = holders.supported()?;
        let mut countries: Vec<Option<Country>> = Vec::new();
        countries.resize_with(MAX_COUNTRY, || None);
        let mut entries: HashMap<String, Entry> = HashMap::new();
        for (code, regions) in from.cast::<PyDict>().map_err(|_| Stop::Decline)?.iter() {
            let code: usize = code.extract().map_err(|_| Stop::Decline)?;
            let country = Country::read(&regions)?;
            for region in &country.regions {
                entries.entry(region.clone()).or_default();
            }
            *countries.get_mut(code).ok_or(Stop::Decline)? = Some(country);
        }
        for region in supported.try_iter()? {
            let region: String = region?.extract().map_err(|_| Stop::Decline)?;
            entries.entry(region).or_default().supported = true;
        }
        Ok(Self {
            changes,
            sizes: size_of(&from, &supported)?,
            countries_from: from.unbind(),
            supported_from: supported.unbind(),
            dictionaries: holders.dictionaries()?.map(Bound::unbind),
            countries,
            entries,
        })
    }

    /// The regions of a country code.
    pub fn country(&self, code: i64) -> Option<&Country> {
        self.countries.get(usize::try_from(code).ok()?)?.as_ref()
    }

    /// Whether the original counts it as a region, which it does only for the exact name.
    pub fn is_supported(&self, region: &str) -> bool {
        self.entries
            .get(region)
            .is_some_and(|entry| entry.supported)
    }

    /// The metadata of a region with this exact name.
    pub fn region(&self, py: Python<'_>, name: &str) -> Step<Option<&Region>> {
        match self.entries.get(name) {
            Some(entry) => load(py, &entry.region, "metadata_for_region", name),
            None => unknown_region(py, name),
        }
    }

    /// The metadata for the short numbers of a region with this exact name.
    pub fn short_region(&self, py: Python<'_>, name: &str) -> Step<Option<&Region>> {
        match self.entries.get(name) {
            Some(entry) => load(py, &entry.short, "short_metadata_for_region", name),
            None => unknown_region(py, name),
        }
    }

    /// The metadata of a region, or of the country code if it belongs to no region.
    pub fn region_or_country(
        &self,
        py: Python<'_>,
        code: i64,
        name: &str,
    ) -> Step<Option<&Region>> {
        if name != NO_REGION {
            return self.region(py, name);
        }
        match self.country(code) {
            Some(country) => load(
                py,
                &country.without_region,
                "metadata_for_nongeo_region",
                code,
            ),
            None => Err(Stop::Decline),
        }
    }

    /// The metadata of the main region of a country code.
    pub fn main_region(&self, py: Python<'_>, code: i64) -> Step<Option<&Region>> {
        match self.country(code) {
            Some(country) => self.region_or_country(py, code, country.main()?),
            None => Ok(None),
        }
    }
}

/// A region that no country code has: only the names of the package's own regions are certain to have no metadata.
fn unknown_region(py: Python<'_>, name: &str) -> Step<Option<&'static Region>> {
    if name == "ZZ" || name.is_empty() {
        return Ok(None);
    }
    let metadata = Holders::get(py)?.metadata;
    let found = metadata.call_method1(intern!(py, "metadata_for_region"), (name,))?;
    let short = metadata.call_method1(intern!(py, "short_metadata_for_region"), (name,))?;
    if found.is_none() && short.is_none() {
        return Ok(None);
    }
    Err(Stop::Decline)
}

fn load<'s, 'py>(
    py: Python<'py>,
    place: &'s Lazy,
    method: &str,
    key: impl IntoPyObject<'py>,
) -> Step<Option<&'s Region>> {
    if let Some(found) = place.get(py) {
        return Ok(Some(found));
    }
    let object = Holders::get(py)?.metadata.call_method1(method, (key,))?;
    if object.is_none() {
        return Ok(None);
    }
    let region = Region::read(&object)?;
    Ok(Some(place.get_or_init(py, || Box::new(region))))
}

impl Country {
    fn read(regions: &Bound<'_, PyAny>) -> Step<Self> {
        let regions: Vec<String> = regions.extract().map_err(|_| Stop::Decline)?;
        if regions.is_empty() || regions.iter().any(|name| *name != name.to_uppercase()) {
            return Err(Stop::Decline);
        }
        Ok(Self {
            regions,
            without_region: PyOnceLock::new(),
        })
    }

    /// The main region.
    pub fn main(&self) -> Step<&str> {
        self.regions
            .first()
            .map(String::as_str)
            .ok_or(Stop::Decline)
    }
}
