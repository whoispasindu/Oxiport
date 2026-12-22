//! Serialization of iCalendar property values and date/time types.

use std::fmt::Write;

use pyo3::exceptions::{PyAttributeError, PyOverflowError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{
    PyDate, PyDateAccess, PyDateTime, PyDelta, PyDeltaAccess, PyDict, PyList, PyString,
    PyTimeAccess,
};

use crate::state::{State, has_own};
use crate::{moment, rule, text};

const MAX_CACHED_ZONES: usize = 64;

/// Remembers which time zones are UTC during one write.
pub struct UtcZones<'py> {
    cache: Vec<(Bound<'py, PyAny>, bool)>,
}

impl<'py> UtcZones<'py> {
    /// Creates an empty UTC timezone cache.
    pub fn new() -> Self {
        Self { cache: Vec::new() }
    }

    /// Reports whether `dt` is in UTC, caching immutable ZoneInfo and timezone objects.
    pub fn is_utc(&mut self, state: &State, dt: &Bound<'py, PyAny>) -> PyResult<bool> {
        let py = dt.py();
        let tzinfo = dt.getattr(intern!(py, "tzinfo"))?;
        if tzinfo.is_none() {
            return Ok(false);
        }
        if !is_cacheable_tz(state, &tzinfo)? {
            return state.is_utc.bind(py).call1((dt,))?.is_truthy();
        }
        if let Some((_, cached)) = self.cache.iter().find(|(known, _)| known.is(&tzinfo)) {
            return Ok(*cached);
        }
        let utc = state.is_utc.bind(py).call1((&tzinfo,))?.is_truthy()?;
        if self.cache.len() < MAX_CACHED_ZONES {
            self.cache.push((tzinfo, utc));
        }
        Ok(utc)
    }
}

/// Appends the text of a value, or returns false (out unchanged) to decline.
pub fn write<'py>(
    state: &State,
    value: &Bound<'py, PyAny>,
    zones: &mut UtcZones<'py>,
    out: &mut String,
) -> PyResult<bool> {
    let py = value.py();
    let kind = value.get_type();
    let types = &state.types;
    if kind.is(types.text.bind(py)) {
        write_text(value, true, out)
    } else if kind.is(types.unknown.bind(py)) {
        write_text(value, false, out)
    } else if kind.is(types.uri.bind(py)) || kind.is(types.address.bind(py)) {
        write_raw_str(value, false, out)
    } else if kind.is(types.moment.bind(py)) {
        write_ddd_types(state, value, zones, out)
    } else if has_own(value, &[intern!(py, "to_ical")])? {
        Ok(false)
    } else if kind.is(types.integer.bind(py)) {
        write_int(value, out)
    } else if kind.is(types.moments.bind(py)) {
        write_ddd_list(state, value, zones, out)
    } else if kind.is(types.category.bind(py)) {
        write_category(state, value, out)
    } else if kind.is(types.recur.bind(py)) {
        rule::write(state, value, zones, out)
    } else if kind.is(types.offset.bind(py)) {
        write_offset(value, out)
    } else {
        Ok(false)
    }
}

/// Appends a date, datetime or timedelta (exact types only); `utc` forces trailing `Z`.
pub fn write_when<'py>(
    state: &State,
    when: &Bound<'py, PyAny>,
    utc: bool,
    zones: &mut UtcZones<'py>,
    out: &mut String,
) -> PyResult<bool> {
    if when.is_exact_instance_of::<PyDateTime>() {
        let dt = when.cast::<PyDateTime>()?;
        let append_z = utc || zones.is_utc(state, when)?;
        moment::write_date(dt.get_year(), dt.get_month(), dt.get_day(), out);
        out.push('T');
        moment::write_time(dt.get_hour(), dt.get_minute(), dt.get_second(), out);
        if append_z {
            out.push('Z');
        }
        return Ok(true);
    }
    if when.is_exact_instance_of::<PyDate>() {
        let d = when.cast::<PyDate>()?;
        moment::write_date(d.get_year(), d.get_month(), d.get_day(), out);
        return Ok(true);
    }
    if when.is_exact_instance_of::<PyDelta>() {
        let td = when.cast::<PyDelta>()?;
        let days = td.get_days();
        if days < 0 && td.get_microseconds() != 0 {
            return Ok(false);
        }
        moment::write_duration(days, td.get_seconds(), out);
        return Ok(true);
    }
    Ok(false)
}

fn is_cacheable_tz(state: &State, tzinfo: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = tzinfo.py();
    let tz_type = tzinfo.get_type();
    if tz_type.is(state.types.fixed_zone.bind(py)) {
        return Ok(true);
    }
    if tz_type.is(state.types.zone.bind(py)) {
        return Ok(get_attr_opt(tzinfo, intern!(py, "key"))?
            .is_some_and(|key| key.is_instance_of::<PyString>()));
    }
    Ok(false)
}

fn get_attr_opt<'py>(
    obj: &Bound<'py, PyAny>,
    name: &Bound<'py, PyString>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = obj.py();
    match obj.getattr(name) {
        Ok(val) => Ok(Some(val)),
        Err(err) if err.is_instance_of::<PyAttributeError>(py) => Ok(None),
        Err(err) => Err(err),
    }
}

fn is_utf8_encoding(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = value.py();
    let Some(enc) = get_attr_opt(value, intern!(py, "encoding"))? else {
        return Ok(false);
    };
    if !enc.is_instance_of::<PyString>() {
        return Ok(false);
    }
    Ok(enc.cast::<PyString>()?.to_cow().is_ok_and(|s| s == "utf-8"))
}

fn write_text(value: &Bound<'_, PyAny>, escape: bool, out: &mut String) -> PyResult<bool> {
    if !is_utf8_encoding(value)? {
        return Ok(false);
    }
    write_raw_str(value, escape, out)
}

fn write_raw_str(value: &Bound<'_, PyAny>, escape: bool, out: &mut String) -> PyResult<bool> {
    let Ok(s) = value.cast::<PyString>()?.to_cow() else {
        return Ok(false);
    };
    if escape {
        text::escape_into(&s, out);
    } else {
        out.push_str(&s);
    }
    Ok(true)
}

fn write_int(value: &Bound<'_, PyAny>, out: &mut String) -> PyResult<bool> {
    let py = value.py();
    let n = match value.extract::<i64>() {
        Ok(n) => n,
        Err(err) if err.is_instance_of::<PyOverflowError>(py) => return Ok(false),
        Err(err) => return Err(err),
    };
    let _ = write!(out, "{n}");
    Ok(true)
}

fn params_is_utc(state: &State, params: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    let py = params.py();
    if !params.get_type().is(state.types.parameters.bind(py)) {
        return Ok(None);
    }
    let dict = params.cast::<PyDict>()?;
    let Some(tzid) = dict.get_item(intern!(py, "TZID"))? else {
        return Ok(Some(false));
    };
    if !tzid.is_instance_of::<PyString>() {
        return Ok(None);
    }
    let Ok(text) = tzid.cast::<PyString>()?.to_cow() else {
        return Ok(None);
    };
    Ok(Some(text == "UTC"))
}

fn write_ddd_types<'py>(
    state: &State,
    value: &Bound<'py, PyAny>,
    zones: &mut UtcZones<'py>,
    out: &mut String,
) -> PyResult<bool> {
    let py = value.py();
    if has_own(value, &[intern!(py, "to_ical")])? {
        return Ok(false);
    }
    let Some(dt) = get_attr_opt(value, intern!(py, "dt"))? else {
        return Ok(false);
    };
    let Some(params) = get_attr_opt(value, intern!(py, "params"))? else {
        return Ok(false);
    };
    let Some(utc) = params_is_utc(state, &params)? else {
        return Ok(false);
    };
    write_when(state, &dt, utc, zones, out)
}

fn write_ddd_list<'py>(
    state: &State,
    value: &Bound<'py, PyAny>,
    zones: &mut UtcZones<'py>,
    out: &mut String,
) -> PyResult<bool> {
    let py = value.py();
    let Some(dts) = get_attr_opt(value, intern!(py, "dts"))? else {
        return Ok(false);
    };
    if !dts.is_exact_instance_of::<PyList>() {
        return Ok(false);
    }
    let start = out.len();
    for (idx, item) in dts.cast::<PyList>()?.iter().enumerate() {
        if !item.get_type().is(state.types.moment.bind(py)) {
            out.truncate(start);
            return Ok(false);
        }
        if idx > 0 {
            out.push(',');
        }
        if !write_ddd_types(state, &item, zones, out)? {
            out.truncate(start);
            return Ok(false);
        }
    }
    Ok(true)
}

fn write_category(state: &State, value: &Bound<'_, PyAny>, out: &mut String) -> PyResult<bool> {
    let py = value.py();
    let Some(cats) = get_attr_opt(value, intern!(py, "cats"))? else {
        return Ok(false);
    };
    if !cats.is_exact_instance_of::<PyList>() {
        return Ok(false);
    }
    let start = out.len();
    for (idx, item) in cats.cast::<PyList>()?.iter().enumerate() {
        if !item.get_type().is(state.types.text.bind(py)) {
            out.truncate(start);
            return Ok(false);
        }
        if idx > 0 {
            out.push(',');
        }
        if !write_text(&item, true, out)? {
            out.truncate(start);
            return Ok(false);
        }
    }
    Ok(true)
}

fn write_offset(value: &Bound<'_, PyAny>, out: &mut String) -> PyResult<bool> {
    let py = value.py();
    let Some(td) = get_attr_opt(value, intern!(py, "td"))? else {
        return Ok(false);
    };
    if !td.is_exact_instance_of::<PyDelta>() {
        return Ok(false);
    }
    let td = td.cast::<PyDelta>()?;
    if td.get_microseconds() != 0 {
        return Ok(false);
    }
    moment::write_offset(td.get_days(), td.get_seconds(), out);
    Ok(true)
}
