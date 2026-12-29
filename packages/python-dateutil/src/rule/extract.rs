//! Extraction and validation of Python `rrule` attributes into `RuleSpec`.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PySet, PyString, PyTuple};

use crate::cal::{to_ordinal, weekday_from_ordinal};
use crate::dt::{DtClasses, WallTime, exact_i32, exact_i64};
use crate::rule::spec::{DtKey, Freq, RuleSpec, UntilSpec};
use crate::stop::{Found, Stop};

const MAX_INTERVAL: i32 = 1_000_000;

/// Extracted inputs ready to construct an `Engine` and `Occurrences`.
#[derive(Debug)]
pub struct Extracted {
    pub spec: RuleSpec,
    pub start: WallTime,
    pub start_wd: u8,
    pub tzinfo: Option<Py<PyAny>>,
    pub until_py: Option<Py<PyAny>>,
}

fn dict_get<'py>(
    dict: &Bound<'py, PyDict>,
    name: &Bound<'py, PyString>,
) -> Found<Bound<'py, PyAny>> {
    dict.get_item(name)?.ok_or(Stop::NotMine)
}

fn read_int_seq(obj: &Bound<'_, PyAny>, allow_none: bool) -> Found<Vec<i32>> {
    if obj.is_none() {
        return if allow_none {
            Ok(Vec::new())
        } else {
            Err(Stop::NotMine)
        };
    }
    let mut out = Vec::new();
    if let Ok(tup) = obj.cast_exact::<PyTuple>() {
        out.reserve(tup.len());
        for item in tup.iter() {
            out.push(exact_i32(&item)?);
        }
    } else if let Ok(set) = obj.cast_exact::<PySet>() {
        out.reserve(set.len());
        for item in set.iter() {
            out.push(exact_i32(&item)?);
        }
    } else {
        return Err(Stop::NotMine);
    }
    Ok(out)
}

fn read_u8_seq(obj: &Bound<'_, PyAny>, max_excl: i32) -> Found<Option<Vec<u8>>> {
    if obj.is_none() {
        return Ok(None);
    }
    let raw = read_int_seq(obj, false)?;
    let mut out = Vec::with_capacity(raw.len());
    for v in raw {
        if v < 0 || v >= max_excl {
            return Err(Stop::NotMine);
        }
        out.push(v as u8);
    }
    out.sort_unstable();
    out.dedup();
    Ok(Some(out))
}

fn read_bynweekday(obj: &Bound<'_, PyAny>) -> Found<Vec<(i32, i32)>> {
    if obj.is_none() {
        return Ok(Vec::new());
    }
    let tup = obj.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
    let mut out = Vec::with_capacity(tup.len());
    for item in tup.iter() {
        let pair = item.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
        if pair.len() != 2 {
            return Err(Stop::NotMine);
        }
        let wd = exact_i32(&pair.get_item(0)?)?;
        let n = exact_i32(&pair.get_item(1)?)?;
        if !(0..7).contains(&wd) || n == 0 || !(-53..=53).contains(&n) {
            return Err(Stop::NotMine);
        }
        out.push((wd, n));
    }
    Ok(out)
}

fn read_timeset(
    dt: &DtClasses,
    obj: &Bound<'_, PyAny>,
    tzinfo: Option<&Bound<'_, PyAny>>,
    freq: Freq,
) -> Found<Vec<(u8, u8, u8)>> {
    if freq >= Freq::Hourly {
        return if obj.is_none() {
            Ok(Vec::new())
        } else {
            Err(Stop::NotMine)
        };
    }
    let tup = obj.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
    let mut out = Vec::with_capacity(tup.len());
    for item in tup.iter() {
        let parts = dt.read_time(&item)?;
        if parts.fold != 0 || parts.microsecond != 0 {
            return Err(Stop::NotMine);
        }
        let same_tz = match (&parts.tzinfo, tzinfo) {
            (None, None) => true,
            (Some(a), Some(b)) => a.is(b),
            _ => false,
        };
        if !same_tz {
            return Err(Stop::NotMine);
        }
        out.push((parts.hour, parts.minute, parts.second));
    }
    Ok(out)
}

fn check_easter_binding(py: Python<'_>, rrule_mod: &Bound<'_, PyAny>) -> Found<()> {
    let easter_mod = rrule_mod.getattr(intern!(py, "easter"))?;
    let sys_mods = py.import("sys")?.getattr("modules")?;
    let expected = sys_mods
        .get_item("oxiport_dateutil.easter")
        .map_err(|_| Stop::NotMine)?;
    if !easter_mod.is(&expected) {
        return Err(Stop::NotMine);
    }
    let fn_obj = easter_mod.getattr(intern!(py, "easter"))?;
    let fn_mod = fn_obj
        .getattr(intern!(py, "__module__"))
        .map_err(|_| Stop::NotMine)?;
    let fn_name = fn_obj
        .getattr(intern!(py, "__name__"))
        .map_err(|_| Stop::NotMine)?;
    let m_str = fn_mod.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let n_str = fn_name
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    if m_str.to_cow().map_err(|_| Stop::NotMine)? != "oxiport_dateutil.easter"
        || n_str.to_cow().map_err(|_| Stop::NotMine)? != "easter"
    {
        return Err(Stop::NotMine);
    }
    Ok(())
}

fn read_until(
    dt: &DtClasses,
    until_obj: &Bound<'_, PyAny>,
    tzinfo: Option<&Bound<'_, PyAny>>,
) -> Found<(UntilSpec, Option<Py<PyAny>>)> {
    if until_obj.is_none() {
        return Ok((UntilSpec::None, None));
    }
    let up = dt.read_datetime(until_obj)?;
    let same = match (&up.tzinfo, tzinfo) {
        (None, None) => true,
        (Some(a), Some(b)) => a.is(b),
        _ => false,
    };
    if same {
        let ord = to_ordinal(up.wall.year, up.wall.month, up.wall.day).ok_or(Stop::NotMine)?;
        let key = DtKey {
            ord,
            hour: up.wall.hour,
            minute: up.wall.minute,
            second: up.wall.second,
            microsecond: up.wall.microsecond,
        };
        Ok((UntilSpec::SameTz(key), None))
    } else {
        Ok((UntilSpec::OtherTz, Some(until_obj.clone().unbind())))
    }
}

fn build_spec(
    py: Python<'_>,
    dt: &DtClasses,
    rrule_mod: &Bound<'_, PyAny>,
    dict: &Bound<'_, PyDict>,
    tzinfo: Option<&Bound<'_, PyAny>>,
    dtstart: DtKey,
    until: UntilSpec,
) -> Found<RuleSpec> {
    let freq =
        Freq::from_i32(exact_i32(&dict_get(dict, intern!(py, "_freq"))?)?).ok_or(Stop::NotMine)?;
    let interval = exact_i32(&dict_get(dict, intern!(py, "_interval"))?)?;
    let wkst = exact_i32(&dict_get(dict, intern!(py, "_wkst"))?)?;
    if !(1..=MAX_INTERVAL).contains(&interval) || !(0..7).contains(&wkst) {
        return Err(Stop::NotMine);
    }
    let count_obj = dict_get(dict, intern!(py, "_count"))?;
    let count = if count_obj.is_none() {
        None
    } else {
        Some(exact_i64(&count_obj)?)
    };
    let byeaster = read_int_seq(&dict_get(dict, intern!(py, "_byeaster"))?, true)?;
    if !byeaster.is_empty() {
        if byeaster.iter().any(|&o| !(-80..=250).contains(&o)) {
            return Err(Stop::NotMine);
        }
        check_easter_binding(py, rrule_mod)?;
    }
    let bysetpos = read_int_seq(&dict_get(dict, intern!(py, "_bysetpos"))?, true)?;
    if bysetpos
        .iter()
        .any(|&p| p == 0 || !(-366..=366).contains(&p))
    {
        return Err(Stop::NotMine);
    }
    Ok(RuleSpec {
        freq,
        interval,
        wkst,
        dtstart,
        count,
        until,
        bymonth: read_int_seq(&dict_get(dict, intern!(py, "_bymonth"))?, true)?,
        byweekno: read_int_seq(&dict_get(dict, intern!(py, "_byweekno"))?, true)?,
        byyearday: read_int_seq(&dict_get(dict, intern!(py, "_byyearday"))?, true)?,
        byweekday: read_int_seq(&dict_get(dict, intern!(py, "_byweekday"))?, true)?,
        bynweekday: read_bynweekday(&dict_get(dict, intern!(py, "_bynweekday"))?)?,
        byeaster,
        bymonthday: read_int_seq(&dict_get(dict, intern!(py, "_bymonthday"))?, false)?,
        bynmonthday: read_int_seq(&dict_get(dict, intern!(py, "_bynmonthday"))?, false)?,
        bysetpos,
        byhour: read_u8_seq(&dict_get(dict, intern!(py, "_byhour"))?, 24)?,
        byminute: read_u8_seq(&dict_get(dict, intern!(py, "_byminute"))?, 60)?,
        bysecond: read_u8_seq(&dict_get(dict, intern!(py, "_bysecond"))?, 60)?,
        base_timeset: read_timeset(dt, &dict_get(dict, intern!(py, "_timeset"))?, tzinfo, freq)?,
    })
}

/// Extracts and validates all fields of `rrule.__dict__`.
pub fn extract_rule(
    py: Python<'_>,
    dt: &DtClasses,
    rrule_mod: &Bound<'_, PyAny>,
    dict: &Bound<'_, PyDict>,
) -> Found<Extracted> {
    let start = dt.read_datetime(&dict_get(dict, intern!(py, "_dtstart"))?)?;
    if start.fold != 0 {
        return Err(Stop::NotMine);
    }
    let tz_obj = dict_get(dict, intern!(py, "_tzinfo"))?;
    let tzinfo = (!tz_obj.is_none()).then_some(tz_obj);
    let tz_ok = match (&start.tzinfo, &tzinfo) {
        (None, None) => true,
        (Some(a), Some(b)) => a.is(b),
        _ => false,
    };
    if !tz_ok {
        return Err(Stop::NotMine);
    }
    let (until, until_py) =
        read_until(dt, &dict_get(dict, intern!(py, "_until"))?, tzinfo.as_ref())?;
    let ord = to_ordinal(start.wall.year, start.wall.month, start.wall.day).ok_or(Stop::NotMine)?;
    let dtstart = DtKey {
        ord,
        hour: start.wall.hour,
        minute: start.wall.minute,
        second: start.wall.second,
        microsecond: start.wall.microsecond,
    };
    let spec = build_spec(py, dt, rrule_mod, dict, tzinfo.as_ref(), dtstart, until)?;
    Ok(Extracted {
        spec,
        start: start.wall,
        start_wd: weekday_from_ordinal(ord),
        tzinfo: tzinfo.map(Bound::unbind),
        until_py,
    })
}
