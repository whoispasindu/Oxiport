//! Entry points for `_get_next` and `_calc_inner` schedule searches.

mod engine;
mod procs;
mod spec;
mod zone;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyTuple};

use crate::search::engine::{find_match, find_next_wall, initial_wall};
use crate::search::spec::{read_schedule, should_union};
use crate::search::zone::{finalize_result, read_cur, read_datetime, resolve_now};
use crate::stop::{Found, Stop};
use crate::watches::Watches;

/// Finds the next or previous datetime and timestamp for `_get_next`.
pub fn following<'py>(
    watches: &Watches,
    me: &Bound<'py, PyAny>,
    is_prev: &Bound<'py, PyAny>,
    ret_type: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyTuple>> {
    let py = me.py();
    let is_prev = is_prev
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    let need_dt = if ret_type.is(py.get_type::<PyFloat>()) {
        false
    } else if ret_type.is(&watches.datetime_cls) {
        true
    } else {
        return Err(Stop::NotMine);
    };
    let dict = watches.check_search_instance(me)?;
    let cur = dict
        .get_item(pyo3::intern!(py, "cur"))?
        .ok_or(Stop::NotMine)?;
    let tzinfo = dict
        .get_item(pyo3::intern!(py, "tzinfo"))?
        .ok_or(Stop::NotMine)?;
    let expanded = dict
        .get_item(pyo3::intern!(py, "expanded"))?
        .ok_or(Stop::NotMine)?;
    let nth = dict
        .get_item(pyo3::intern!(py, "nth_weekday_of_month"))?
        .ok_or(Stop::NotMine)?;
    let nearest = dict
        .get_item(pyo3::intern!(py, "nearest_weekday"))?
        .ok_or(Stop::NotMine)?;
    let expressions = dict
        .get_item(pyo3::intern!(py, "expressions"))?
        .ok_or(Stop::NotMine)?;
    let day_or = read_bool_attr(&dict, pyo3::intern!(py, "_day_or"))?;
    let cron_bug = read_bool_attr(&dict, pyo3::intern!(py, "_implement_cron_bug"))?;
    let max_years = read_max_years(&dict)?;
    let schedule = read_schedule(&expanded, &nth, &nearest)?;
    let union = should_union(&schedule, day_or, cron_bug, &expressions)?;
    let (utc_wall, utc_usec) = read_cur(&cur)?;
    let (now_wall, now_usec, kind) = resolve_now(watches, &tzinfo, utc_wall, utc_usec)?;
    let start =
        initial_wall(now_wall, now_usec, schedule.has_second(), is_prev).ok_or(Stop::NotMine)?;
    let matched =
        find_next_wall(py, &schedule, start, is_prev, max_years, union)?.ok_or(Stop::NotMine)?;
    let (dt, ts) = finalize_result(watches, &tzinfo, kind, matched, is_prev, need_dt)?;
    Ok(PyTuple::new(py, [dt, PyFloat::new(py, ts).into_any()])?)
}

/// Finds the first matching naive wall time for `_calc_inner` on non-standard time zones.
pub fn search<'py>(
    watches: &Watches,
    me: &Bound<'py, PyAny>,
    unaware_time: &Bound<'py, PyAny>,
    expanded: &Bound<'py, PyAny>,
    nth_weekday: &Bound<'py, PyAny>,
    is_prev: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyAny>> {
    let py = me.py();
    let is_prev = is_prev
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    let dict = watches.check_search_instance(me)?;
    let (start_wall, usec, fold) = read_datetime(watches, unaware_time)?;
    if usec != 0 || fold != 0 || !unaware_time.getattr(pyo3::intern!(py, "tzinfo"))?.is_none() {
        return Err(Stop::NotMine);
    }
    let nearest = dict
        .get_item(pyo3::intern!(py, "nearest_weekday"))?
        .ok_or(Stop::NotMine)?;
    let max_years = read_max_years(&dict)?;
    let schedule = read_schedule(expanded, nth_weekday, &nearest)?;
    let found = find_match(py, &schedule, start_wall, is_prev, max_years)?.ok_or(Stop::NotMine)?;
    watches.make_naive_datetime(py, found)
}

fn read_bool_attr(
    dict: &Bound<'_, PyDict>,
    name: &Bound<'_, pyo3::types::PyString>,
) -> Found<bool> {
    Ok(dict
        .get_item(name)?
        .ok_or(Stop::NotMine)?
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true())
}

fn read_max_years(dict: &Bound<'_, PyDict>) -> Found<i32> {
    let py = dict.py();
    let obj = dict
        .get_item(pyo3::intern!(py, "_max_years_between_matches"))?
        .ok_or(Stop::NotMine)?;
    if obj.is_instance_of::<PyBool>() {
        return Err(Stop::NotMine);
    }
    let val = obj
        .cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<i32>()
        .map_err(|_| Stop::NotMine)?;
    if val < 0 {
        return Err(Stop::NotMine);
    }
    Ok(val)
}
