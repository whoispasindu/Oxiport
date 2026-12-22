//! Which metadata is in use.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PySet, PyTuple};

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

fn metadata(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static CLASS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    CLASS.import(py, "oxiport_phonenumbers.phonemetadata", "PhoneMetadata")
}

type Lazy = PyOnceLock<Box<Region>>;

/// The regions that share a country code. The first one is the main region.
pub struct Country {
    pub regions: Vec<String>,
    from: Py<PyAny>,
    without_region: Lazy,
}

struct Entry {
    region: Lazy,
    short: Lazy,
}

impl Default for Entry {
    fn default() -> Self {
        Self {
            region: PyOnceLock::new(),
            short: PyOnceLock::new(),
        }
    }
}

/// The metadata that is in use, converted as far as it was needed.
pub struct State {
    changes: u64,
    countries_from: Py<PyDict>,
    supported: Py<PySet>,
    countries: Vec<Option<Country>>,
    entries: HashMap<String, Entry>,
}

impl State {
    /// The converted metadata, which is made again after a change.
    pub fn current(py: Python<'_>) -> Step<Arc<Self>> {
        let known = CURRENT.try_lock().map_err(|_| Stop::Decline)?.clone();
        if let Some(state) = known
            && state.changes == CHANGES.load(Ordering::Relaxed)
        {
            return Ok(state);
        }
        let state = Arc::new(Self::read(py)?);
        let old = CURRENT
            .try_lock()
            .map_err(|_| Stop::Decline)?
            .replace(state.clone());
        drop(old);
        Ok(state)
    }

    fn read(py: Python<'_>) -> Step<Self> {
        let changes = CHANGES.load(Ordering::Relaxed);
        let util = py.import("oxiport_phonenumbers.phonenumberutil")?;
        let from = util.getattr("COUNTRY_CODE_TO_REGION_CODE")?;
        let from = from
            .cast_into_exact::<PyDict>()
            .map_err(|_| Stop::Decline)?;
        let supported = util.getattr("SUPPORTED_REGIONS")?;
        let supported = supported
            .cast_into_exact::<PySet>()
            .map_err(|_| Stop::Decline)?;
        let mut countries: Vec<Option<Country>> = Vec::new();
        countries.resize_with(MAX_COUNTRY, || None);
        let mut entries: HashMap<String, Entry> = HashMap::new();
        for (code, regions) in from.iter() {
            let code: usize = code.extract().map_err(|_| Stop::Decline)?;
            let country = Country::read(&regions)?;
            for region in &country.regions {
                entries.entry(region.clone()).or_default();
            }
            *countries.get_mut(code).ok_or(Stop::Decline)? = Some(country);
        }
        Ok(Self {
            changes,
            countries_from: from.unbind(),
            supported: supported.unbind(),
            countries,
            entries,
        })
    }

    /// The regions of a country code.
    pub fn country(&self, py: Python<'_>, code: i64) -> Step<Option<&Country>> {
        let place = usize::try_from(code).ok();
        let known = place.and_then(|place| self.countries.get(place)?.as_ref());
        let now = self.countries_from.bind(py).get_item(code)?;
        match (&now, known) {
            (None, None) => Ok(None),
            (Some(now), Some(known)) if now.is(&known.from) => Ok(Some(known)),
            _ => {
                forget();
                Err(Stop::Decline)
            }
        }
    }

    /// Whether the original counts it as a region, which it does only for the exact name.
    pub fn is_supported(&self, py: Python<'_>, region: &str) -> Step<bool> {
        Ok(self.supported.bind(py).contains(region)?)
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
        match self.country(py, code)? {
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
        match self.country(py, code)? {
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
    let metadata = metadata(py)?;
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
    let object = metadata(py)?.call_method1(method, (key,))?;
    if object.is_none() {
        return Ok(None);
    }
    let region = Region::read(&object)?;
    Ok(Some(place.get_or_init(py, || Box::new(region))))
}

impl Country {
    fn read(regions: &Bound<'_, PyAny>) -> Step<Self> {
        let from = regions.cast_exact::<PyTuple>().map_err(|_| Stop::Decline)?;
        let regions: Vec<String> = from.extract().map_err(|_| Stop::Decline)?;
        if regions.is_empty() || regions.iter().any(|name| *name != name.to_uppercase()) {
            return Err(Stop::Decline);
        }
        Ok(Self {
            regions,
            from: from.clone().into_any().unbind(),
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
