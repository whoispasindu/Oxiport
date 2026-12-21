//! Property value constructors and timezone lookup cache for the reader.

use std::collections::HashMap;

use pyo3::exceptions::PyAttributeError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDate, PyDateTime, PyDelta, PyList, PyType, PyTzInfo};

use crate::moment::{self, Moment, When};
use crate::rule;
use crate::state::State;
use crate::text;

/// The value classes the reader can build itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `vText`.
    Text,
    /// `vUri`.
    Uri,
    /// `vCalAddress`.
    Address,
    /// `vUnknown`.
    Unknown,
    /// `vInt`.
    Integer,
    /// `vDDDTypes`.
    Moment,
    /// `vDDDLists`.
    Moments,
    /// `vUTCOffset`.
    Offset,
    /// `vRecur`.
    Recur,
}

/// Identifies the `Kind` of a property value class by object identity.
pub fn kind_of(state: &State, class: &Bound<'_, PyAny>) -> Option<Kind> {
    let py = class.py();
    let types = &state.types;
    if class.is(types.text.bind(py).as_any()) {
        Some(Kind::Text)
    } else if class.is(types.moment.bind(py).as_any()) {
        Some(Kind::Moment)
    } else if class.is(types.moments.bind(py).as_any()) {
        Some(Kind::Moments)
    } else if class.is(types.address.bind(py).as_any()) {
        Some(Kind::Address)
    } else if class.is(types.uri.bind(py).as_any()) {
        Some(Kind::Uri)
    } else if class.is(types.unknown.bind(py).as_any()) {
        Some(Kind::Unknown)
    } else if class.is(types.integer.bind(py).as_any()) {
        Some(Kind::Integer)
    } else if class.is(types.offset.bind(py).as_any()) {
        Some(Kind::Offset)
    } else if class.is(types.recur.bind(py).as_any()) {
        Some(Kind::Recur)
    } else {
        None
    }
}

/// Per-call cache of time zones.
pub struct Zones<'py> {
    tzp: Bound<'py, PyAny>,
    zone_provider: Bound<'py, PyType>,
    provider: Option<Bound<'py, PyAny>>,
    direct: bool,
    utc: Option<Bound<'py, PyTzInfo>>,
    cache: HashMap<String, Option<Bound<'py, PyAny>>>,
}

impl<'py> Zones<'py> {
    /// Creates an empty timezone cache bound to the current `tzp` provider.
    pub fn new(py: Python<'py>, state: &State) -> PyResult<Self> {
        let tzp = state.tzp.bind(py).clone();
        let zone_provider = state.types.zone_provider.bind(py).clone();
        let provider = current_provider(&tzp)?;
        let direct = is_zone_provider(provider.as_ref(), &zone_provider);
        Ok(Self {
            tzp,
            zone_provider,
            provider,
            direct,
            utc: None,
            cache: HashMap::new(),
        })
    }

    /// Drops all cached timezone lookups.
    pub fn clear(&mut self) {
        self.cache.clear();
        self.utc = None;
    }

    /// Looks up `tzid` via `tzp.timezone`, caching ids that do not start with `/`.
    pub fn find(&mut self, tzid: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.sync_provider()?;
        if let Some(cached) = self.cache.get(tzid) {
            return Ok(cached.clone());
        }
        let py = self.tzp.py();
        let tz = self.tzp.call_method1(intern!(py, "timezone"), (tzid,))?;
        let found = (!tz.is_none()).then_some(tz);
        if !tzid.starts_with('/') {
            self.cache.insert(tzid.to_owned(), found.clone());
        }
        Ok(found)
    }

    fn sync_provider(&mut self) -> PyResult<()> {
        let current = current_provider(&self.tzp)?;
        let same = match (&self.provider, &current) {
            (Some(old), Some(new)) => old.is(new),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.direct = is_zone_provider(current.as_ref(), &self.zone_provider);
            self.provider = current;
            self.clear();
        }
        Ok(())
    }

    fn localize(
        &mut self,
        py: Python<'py>,
        m: Moment,
        tz: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.sync_provider()?;
        match (self.direct, tz.cast::<PyTzInfo>()) {
            (true, Ok(tzinfo)) => Ok(new_datetime(py, m, Some(tzinfo))?.into_any()),
            _ => {
                let naive = new_datetime(py, m, None)?;
                self.tzp.call_method1(intern!(py, "localize"), (naive, tz))
            }
        }
    }

    fn localize_utc(&mut self, py: Python<'py>, m: Moment) -> PyResult<Bound<'py, PyAny>> {
        self.sync_provider()?;
        if let Some(tzinfo) = &self.utc {
            return Ok(new_datetime(py, m, Some(tzinfo))?.into_any());
        }
        let naive = new_datetime(py, m, None)?;
        let dt = self
            .tzp
            .call_method1(intern!(py, "localize_utc"), (naive,))?;
        if self.direct {
            self.utc = dt
                .getattr(intern!(py, "tzinfo"))?
                .cast_into::<PyTzInfo>()
                .ok();
        }
        Ok(dt)
    }
}

fn current_provider<'py>(tzp: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = tzp.py();
    match tzp.getattr(intern!(py, "_TZP__provider")) {
        Ok(provider) => Ok(Some(provider)),
        Err(err) if err.is_instance_of::<PyAttributeError>(py) => Ok(None),
        Err(err) => Err(err),
    }
}

fn is_zone_provider(
    provider: Option<&Bound<'_, PyAny>>,
    zone_provider: &Bound<'_, PyType>,
) -> bool {
    provider.is_some_and(|p| p.get_type().is(zone_provider))
}

/// Builds the value object for one property without params set on it, or `None` to decline.
pub fn build<'py>(
    py: Python<'py>,
    state: &State,
    kind: Kind,
    raw: &str,
    tzid: Option<&str>,
    zones: &mut Zones<'py>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if !matches!(kind, Kind::Moment | Kind::Moments) && tzid.is_some_and(|s| !s.is_empty()) {
        return Ok(None);
    }
    match kind {
        Kind::Text => build_text(py, state, &state.types.text, &text::unescape(raw)).map(Some),
        Kind::Unknown => build_text(py, state, &state.types.unknown, raw).map(Some),
        Kind::Uri => build_uri(py, state, &state.types.uri, raw),
        Kind::Address => build_uri(py, state, &state.types.address, raw),
        Kind::Integer => build_int(py, state, raw),
        Kind::Moment => build_moment(py, state, raw, tzid, zones),
        Kind::Moments => build_moments(py, state, raw, tzid, zones),
        Kind::Offset => build_offset(py, state, raw),
        Kind::Recur => rule::build(py, state, raw, zones),
    }
}

/// Builds a `vCategory` from the raw value without setting its own `params`.
pub fn categories<'py>(py: Python<'py>, state: &State, raw: &str) -> PyResult<Bound<'py, PyAny>> {
    let parts = text::split_commas(raw);
    let mut items = Vec::with_capacity(parts.len());
    for part in parts {
        let item = build_text(py, state, &state.types.text, &part)?;
        let empty = state.dict_new(py, &state.types.parameters)?;
        item.setattr(intern!(py, "params"), empty)?;
        items.push(item);
    }
    let obj = state.object_new(py, &state.types.category)?;
    obj.setattr(intern!(py, "cats"), PyList::new(py, items)?)?;
    Ok(obj)
}

/// Returns the Python `date`, `datetime`, or `timedelta` for `text`, or `None` to decline.
pub fn moment<'py>(
    py: Python<'py>,
    _state: &State,
    text: &str,
    tzid: Option<&str>,
    zones: &mut Zones<'py>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(when) = moment::parse(text) else {
        return Ok(None);
    };
    build_when(py, when, tzid.filter(|s| !s.is_empty()), zones)
}

fn build_when<'py>(
    py: Python<'py>,
    when: When,
    tzid: Option<&str>,
    zones: &mut Zones<'py>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    match when {
        When::Date(year, month, day) => {
            if tzid.is_some() {
                return Ok(None);
            }
            Ok(Some(PyDate::new(py, year, month, day)?.into_any()))
        }
        When::DateTime(m) => build_datetime(py, m, tzid, zones).map(Some),
        When::Duration {
            negative,
            days,
            seconds,
        } => build_duration(py, negative, days, seconds),
    }
}

fn build_text<'py>(
    py: Python<'py>,
    state: &State,
    class: &Py<PyType>,
    value: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let obj = state.str_new(py, class, value)?;
    obj.setattr(intern!(py, "encoding"), intern!(py, "utf-8"))?;
    Ok(obj)
}

fn build_uri<'py>(
    py: Python<'py>,
    state: &State,
    class: &Py<PyType>,
    raw: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let unescaped = text::unescape(raw);
    if unescaped.contains(['\r', '\n']) {
        return Ok(None);
    }
    Ok(Some(state.str_new(py, class, &unescaped)?))
}

fn build_int<'py>(
    py: Python<'py>,
    state: &State,
    raw: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(number) = parse_int(raw) else {
        return Ok(None);
    };
    Ok(Some(state.int_new(py, &state.types.integer, number)?))
}

fn parse_int(raw: &str) -> Option<i64> {
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    if !(1..=9).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse::<i64>().ok()
}

fn build_moment<'py>(
    py: Python<'py>,
    state: &State,
    raw: &str,
    tzid: Option<&str>,
    zones: &mut Zones<'py>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if raw.contains('\\') {
        return Ok(None);
    }
    let Some(dt) = moment(py, state, raw, tzid, zones)? else {
        return Ok(None);
    };
    let obj = state.object_new(py, &state.types.moment)?;
    obj.setattr(intern!(py, "dt"), dt)?;
    Ok(Some(obj))
}

fn build_moments<'py>(
    py: Python<'py>,
    state: &State,
    raw: &str,
    tzid: Option<&str>,
    zones: &mut Zones<'py>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if raw.is_empty() || raw.contains('\\') {
        return Ok(None);
    }
    let tzid = tzid.filter(|s| !s.is_empty());
    let mut parsed = Vec::new();
    for part in raw.split(',') {
        let Some(when) = moment::parse(part) else {
            return Ok(None);
        };
        if tzid.is_some() && matches!(when, When::Date(..)) {
            return Ok(None);
        }
        parsed.push(when);
    }
    let mut items = Vec::with_capacity(parsed.len());
    for when in parsed {
        let Some(dt) = build_when(py, when, tzid, zones)? else {
            return Ok(None);
        };
        items.push(dt);
    }
    let list = PyList::new(py, items)?;
    state.types.moments.bind(py).call1((list,)).map(Some)
}

fn build_offset<'py>(
    py: Python<'py>,
    state: &State,
    raw: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(seconds) = moment::parse_offset(raw) else {
        return Ok(None);
    };
    let td = PyDelta::new(py, 0, seconds, 0, true)?;
    let obj = state.object_new(py, &state.types.offset)?;
    obj.setattr(intern!(py, "td"), td)?;
    Ok(Some(obj))
}

fn new_datetime<'py>(
    py: Python<'py>,
    m: Moment,
    tz: Option<&Bound<'py, PyTzInfo>>,
) -> PyResult<Bound<'py, PyDateTime>> {
    PyDateTime::new(
        py, m.year, m.month, m.day, m.hour, m.minute, m.second, 0, tz,
    )
}

fn build_datetime<'py>(
    py: Python<'py>,
    m: Moment,
    tzid: Option<&str>,
    zones: &mut Zones<'py>,
) -> PyResult<Bound<'py, PyAny>> {
    let tz = match tzid {
        Some(id) => zones.find(id)?,
        None => None,
    };
    if let Some(tz) = tz {
        return zones.localize(py, m, &tz);
    }
    if m.utc {
        return zones.localize_utc(py, m);
    }
    Ok(new_datetime(py, m, None)?.into_any())
}

fn build_duration<'py>(
    py: Python<'py>,
    negative: bool,
    days: i32,
    seconds: i32,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let (days, seconds) = if negative {
        let (Some(d), Some(s)) = (days.checked_neg(), seconds.checked_neg()) else {
            return Ok(None);
        };
        (d, s)
    } else {
        (days, seconds)
    };
    Ok(Some(PyDelta::new(py, days, seconds, 0, true)?.into_any()))
}
