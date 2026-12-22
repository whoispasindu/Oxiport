//! Where descriptions come from: the packed tables, or dictionaries that a program put in their place.

use std::sync::LazyLock;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyString, PyTuple};

use super::table::{Entry, Names, Prefixes};
use crate::number::integer;
use crate::stop::{Step, Stop};

static GEOCODER: LazyLock<Prefixes> = LazyLock::new(|| {
    Prefixes::new(include_bytes!(
        "../../python/oxiport_phonenumbers/tables/geocoder.bin"
    ))
});
static CARRIER: LazyLock<Prefixes> = LazyLock::new(|| {
    Prefixes::new(include_bytes!(
        "../../python/oxiport_phonenumbers/tables/carrier.bin"
    ))
});
static TIMEZONE: LazyLock<Prefixes> = LazyLock::new(|| {
    Prefixes::new(include_bytes!(
        "../../python/oxiport_phonenumbers/tables/timezone.bin"
    ))
});
static NAMES: LazyLock<Names> = LazyLock::new(|| {
    Names::new(include_bytes!(
        "../../python/oxiport_phonenumbers/tables/names.bin"
    ))
});

/// One kind of prefix data and the Python module that uses it.
pub struct Data {
    table: &'static LazyLock<Prefixes>,
    module: &'static str,
    name: &'static str,
    longest: &'static str,
    globals: PyOnceLock<Py<PyDict>>,
    /// The dictionary, once a program has it and can change it.
    shared: PyOnceLock<Py<PyDict>>,
}

/// The places of the geocoder.
pub static PLACES: Data = Data {
    table: &GEOCODER,
    module: "oxiport_phonenumbers.geocoder",
    name: "GEOCODE_DATA",
    longest: "GEOCODE_LONGEST_PREFIX",
    globals: PyOnceLock::new(),
    shared: PyOnceLock::new(),
};

/// The carriers.
pub static CARRIERS: Data = Data {
    table: &CARRIER,
    module: "oxiport_phonenumbers.carrier",
    name: "CARRIER_DATA",
    longest: "CARRIER_LONGEST_PREFIX",
    globals: PyOnceLock::new(),
    shared: PyOnceLock::new(),
};

/// The time zones.
pub static TIME_ZONES: Data = Data {
    table: &TIMEZONE,
    module: "oxiport_phonenumbers.timezone",
    name: "TIMEZONE_DATA",
    longest: "TIMEZONE_LONGEST_PREFIX",
    globals: PyOnceLock::new(),
    shared: PyOnceLock::new(),
};

static NAMES_SHARED: PyOnceLock<Py<PyDict>> = PyOnceLock::new();

/// The data that is in use now.
pub enum Source<'py> {
    Table(&'static Prefixes),
    Dictionary(Bound<'py, PyDict>),
}

/// What the data has for one prefix.
pub enum Found<'py> {
    Entry(usize, Entry),
    Value(Bound<'py, PyAny>),
}

impl Data {
    fn globals<'py>(&'static self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let globals = self
            .globals
            .get_or_try_init(py, || PyResult::Ok(py.import(self.module)?.dict().unbind()))?;
        Ok(globals.bind(py).clone())
    }

    /// The data in use and the length of its longest prefix.
    pub fn current<'py>(&'static self, py: Python<'py>) -> Step<(Source<'py>, usize)> {
        let globals = self.globals(py)?;
        let longest = globals.get_item(self.longest)?.ok_or(Stop::Decline)?;
        let longest = usize::try_from(integer(&longest)?).map_err(|_| Stop::Decline)?;
        let own = globals.get_item(self.name)?;
        let own = match (own, self.shared.get(py)) {
            (Some(own), _) => own,
            (None, Some(shared)) => shared.bind(py).clone().into_any(),
            (None, None) => return Ok((Source::Table(self.table), longest)),
        };
        let own = own.cast_into_exact::<PyDict>().map_err(|_| Stop::Decline)?;
        Ok((Source::Dictionary(own), longest))
    }

    /// All data as a dictionary, which the program can then change.
    fn dictionary<'py>(
        &self,
        py: Python<'py>,
        value: impl Fn(Entry) -> PyResult<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        if let Some(shared) = self.shared.get(py) {
            return Ok(shared.bind(py).clone());
        }
        let data = PyDict::new(py);
        for position in 0..self.table.len() {
            let entry = self.table.entry(self.table.entry_number(position));
            data.set_item(self.table.prefix(position).to_string(), value(entry)?)?;
        }
        Ok(self
            .shared
            .get_or_init(py, || data.unbind())
            .bind(py)
            .clone())
    }
}

impl<'py> Source<'py> {
    /// What is known about exactly this prefix.
    pub fn find(&self, prefix: &str) -> Step<Option<Found<'py>>> {
        match self {
            Self::Table(table) => Ok(table
                .find(prefix.as_bytes())
                .map(|number| Found::Entry(number, table.entry(number)))),
            Self::Dictionary(data) => Ok(data.get_item(prefix)?.map(Found::Value)),
        }
    }
}

impl<'py> Found<'py> {
    /// The text in a language.
    pub fn get(&self, py: Python<'py>, language: &str) -> Step<Option<Bound<'py, PyAny>>> {
        match self {
            Self::Entry(_, entry) => Ok(entry
                .get(language)
                .map(|text| PyString::new(py, text).into_any())),
            Self::Value(value) => {
                let names = value.cast_exact::<PyDict>().map_err(|_| Stop::Decline)?;
                Ok(names.get_item(language)?)
            }
        }
    }

    /// The time zones.
    pub fn time_zones(self, py: Python<'py>) -> Step<Bound<'py, PyAny>> {
        static ZONES: PyOnceLock<Vec<Py<PyTuple>>> = PyOnceLock::new();
        match self {
            Self::Value(value) => Ok(value),
            Self::Entry(number, _) => {
                let zones = ZONES.get_or_try_init(py, || {
                    (0..TIMEZONE.entry_count())
                        .map(|number| Ok(zones_of(py, TIMEZONE.entry(number))?.unbind()))
                        .collect::<PyResult<_>>()
                })?;
                let zones = zones.get(number).ok_or(Stop::Decline)?;
                Ok(zones.bind(py).clone().into_any())
            }
        }
    }
}

fn zones_of<'py>(py: Python<'py>, entry: Entry) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(py, entry.items().map(|(_, zone)| zone).collect::<Vec<_>>())
}

fn names_of<'py>(py: Python<'py>, entry: Entry) -> PyResult<Bound<'py, PyAny>> {
    let names = PyDict::new(py);
    for (language, text) in entry.items() {
        names.set_item(language, text)?;
    }
    Ok(names.into_any())
}

/// Build `GEOCODE_DATA`.
#[pyfunction]
pub fn geocode_data(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    PLACES.dictionary(py, |entry| names_of(py, entry))
}

/// Build `CARRIER_DATA`.
#[pyfunction]
pub fn carrier_data(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    CARRIERS.dictionary(py, |entry| names_of(py, entry))
}

/// Build `TIMEZONE_DATA`.
#[pyfunction]
pub fn timezone_data(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    TIME_ZONES.dictionary(py, |entry| Ok(zones_of(py, entry)?.into_any()))
}

/// Build `LOCALE_DATA`.
#[pyfunction]
pub fn locale_data(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    if let Some(shared) = NAMES_SHARED.get(py) {
        return Ok(shared.bind(py).clone());
    }
    let data = PyDict::new(py);
    for (region, texts) in NAMES.all() {
        let names = PyDict::new(py);
        for (language, text) in texts {
            names.set_item(language, text)?;
        }
        data.set_item(region, names)?;
    }
    Ok(NAMES_SHARED
        .get_or_init(py, || data.unbind())
        .bind(py)
        .clone())
}

/// The name of a region in a language, like `_region_display_name`.
pub fn region_name(py: Python<'_>, region: &str, language: &str) -> Step<String> {
    let find = |language: &str| -> Step<Option<String>> {
        let globals = PLACES.globals(py)?;
        let own = globals.get_item(intern!(py, "LOCALE_DATA"))?;
        let own = match (own, NAMES_SHARED.get(py)) {
            (Some(own), _) => own,
            (None, Some(shared)) => shared.bind(py).clone().into_any(),
            (None, None) => return Ok(NAMES.get(region, language).map(str::to_owned)),
        };
        let own = own.cast_exact::<PyDict>().map_err(|_| Stop::Decline)?;
        let Some(names) = own.get_item(region)? else {
            return Ok(None);
        };
        let names = names.cast_exact::<PyDict>().map_err(|_| Stop::Decline)?;
        let name = names.get_item(language)?;
        name.map(|name| name.extract().map_err(|_| Stop::Decline))
            .transpose()
    };
    let name = find(language)?.unwrap_or_default();
    match name.strip_prefix('*') {
        Some(other) => Ok(find(other)?.unwrap_or_default()),
        None => Ok(name),
    }
}
