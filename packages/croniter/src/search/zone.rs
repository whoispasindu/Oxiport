//! Time zone handling and Python datetime construction for `_get_next`.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyFloat, PyInt};

use crate::clock::{WallTime, days_from_civil, timestamp_to_wall, wall_to_timestamp};
use crate::stop::{Found, Stop};
use crate::watches::Watches;

/// Last second of the year 3000, the end of the range Windows converts.
const WINDOWS_LAST: f64 = 32_535_215_999.0;

/// How a supported `tzinfo` maps between UTC timestamps and wall times.
#[derive(Debug, Clone, Copy)]
pub enum ZoneKind {
    Naive,
    Fixed(i64),
    ZoneInfo(i64),
}

/// Whether `datetime.fromtimestamp` answers this timestamp on the current system.
fn system_converts(timestamp: f64) -> bool {
    !cfg!(windows) || (0.0..=WINDOWS_LAST).contains(&timestamp)
}

/// Converts `cur` (exact int or finite float) to a UTC wall time and microseconds.
///
/// Windows refuses dates before 1970 and after the year 3000; the Python code then raises its error.
pub fn read_cur(cur: &Bound<'_, PyAny>) -> Found<(WallTime, u32)> {
    if cur.is_instance_of::<PyBool>() {
        return Err(Stop::NotMine);
    }
    if let Ok(int_val) = cur.cast_exact::<PyInt>() {
        let secs = int_val.extract::<i64>().map_err(|_| Stop::NotMine)?;
        if !system_converts(secs as f64) {
            return Err(Stop::NotMine);
        }
        let wall = WallTime::from_epoch_seconds(secs).ok_or(Stop::NotMine)?;
        return Ok((wall, 0));
    }
    if let Ok(float_val) = cur.cast_exact::<PyFloat>() {
        let value = float_val.value();
        if !system_converts(value) {
            return Err(Stop::NotMine);
        }
        return timestamp_to_wall(value).ok_or(Stop::NotMine);
    }
    Err(Stop::NotMine)
}

/// Reads wall-clock components from an exact `datetime.datetime`.
pub fn read_datetime(watches: &Watches, obj: &Bound<'_, PyAny>) -> Found<(WallTime, u32, u8)> {
    let py = obj.py();
    if !obj.get_type().is(&watches.datetime_cls) {
        return Err(Stop::NotMine);
    }
    let year: i32 = obj.getattr(pyo3::intern!(py, "year"))?.extract()?;
    let month: u8 = obj.getattr(pyo3::intern!(py, "month"))?.extract()?;
    let day: u8 = obj.getattr(pyo3::intern!(py, "day"))?.extract()?;
    let hour: u8 = obj.getattr(pyo3::intern!(py, "hour"))?.extract()?;
    let minute: u8 = obj.getattr(pyo3::intern!(py, "minute"))?.extract()?;
    let second: u8 = obj.getattr(pyo3::intern!(py, "second"))?.extract()?;
    let microsecond: u32 = obj.getattr(pyo3::intern!(py, "microsecond"))?.extract()?;
    let fold: u8 = obj.getattr(pyo3::intern!(py, "fold"))?.extract()?;
    let wall = WallTime::new(year, month, day, hour, minute, second).ok_or(Stop::NotMine)?;
    Ok((wall, microsecond, fold))
}

/// Resolves `cur` into local wall time for naive, fixed-offset, or `ZoneInfo` time zones.
pub fn resolve_now(
    watches: &Watches,
    tzinfo: &Bound<'_, PyAny>,
    utc_wall: WallTime,
    utc_usec: u32,
) -> Found<(WallTime, u32, ZoneKind)> {
    if tzinfo.is_none() {
        return Ok((utc_wall, utc_usec, ZoneKind::Naive));
    }
    let py = tzinfo.py();
    let ty = tzinfo.get_type();
    if ty.is(&watches.timezone_cls) || ty.is(&watches.tzutc_cls) {
        let off_obj = tzinfo.call_method1(pyo3::intern!(py, "utcoffset"), (py.None(),))?;
        let offset = read_offset_secs(watches, &off_obj)?;
        let local = utc_wall.add_seconds(offset).ok_or(Stop::NotMine)?;
        return Ok((local, utc_usec, ZoneKind::Fixed(offset)));
    }
    if ty.is(&watches.zoneinfo_cls) {
        let utc_dt =
            watches.make_datetime(py, utc_wall, utc_usec, watches.utc_tz.bind(py), false)?;
        let now_dt = utc_dt.call_method1(pyo3::intern!(py, "astimezone"), (tzinfo,))?;
        let (local, usec, _) = read_datetime(watches, &now_dt)?;
        let off_obj = tzinfo.call_method1(pyo3::intern!(py, "utcoffset"), (&now_dt,))?;
        let offset = read_offset_secs(watches, &off_obj)?;
        return Ok((local, usec, ZoneKind::ZoneInfo(offset)));
    }
    Err(Stop::NotMine)
}

/// Verifies the zone offset at the found wall time and builds the Python return pair.
pub fn finalize_result<'py>(
    watches: &Watches,
    tzinfo: &Bound<'py, PyAny>,
    kind: ZoneKind,
    matched: (WallTime, Option<WallTime>),
    is_prev: bool,
    need_dt: bool,
) -> Found<(Bound<'py, PyAny>, f64)> {
    let (winner, loser) = matched;
    let py = tzinfo.py();
    match kind {
        ZoneKind::Naive => {
            let ts = wall_to_timestamp(winner, 0).ok_or(Stop::NotMine)?;
            let dt = if need_dt {
                watches.make_naive_datetime(py, winner)?
            } else {
                py.None().into_bound(py)
            };
            Ok((dt, ts))
        }
        ZoneKind::Fixed(offset) => {
            let ts = wall_to_timestamp(winner, offset).ok_or(Stop::NotMine)?;
            let dt = if need_dt {
                watches.make_datetime(py, winner, 0, tzinfo, is_prev)?
            } else {
                py.None().into_bound(py)
            };
            Ok((dt, ts))
        }
        ZoneKind::ZoneInfo(offset) => {
            let (dt0, dt1) = check_zoneinfo_wall(watches, tzinfo, winner, offset)?;
            if let Some(other) = loser {
                let d1 = days_from_civil(winner.year, winner.month, winner.day);
                let d2 = days_from_civil(other.year, other.month, other.day);
                if (d1 - d2).abs() <= 1 {
                    check_zoneinfo_wall(watches, tzinfo, other, offset)?;
                }
            }
            let ts = wall_to_timestamp(winner, offset).ok_or(Stop::NotMine)?;
            let dt = if need_dt {
                if is_prev { dt1 } else { dt0 }
            } else {
                py.None().into_bound(py)
            };
            Ok((dt, ts))
        }
    }
}

fn check_zoneinfo_wall<'py>(
    watches: &Watches,
    tzinfo: &Bound<'py, PyAny>,
    wall: WallTime,
    expected_offset: i64,
) -> Found<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
    let py = tzinfo.py();
    let dt0 = watches.make_datetime(py, wall, 0, tzinfo, false)?;
    let dt1 = watches.make_datetime(py, wall, 0, tzinfo, true)?;
    let off0 = tzinfo.call_method1(pyo3::intern!(py, "utcoffset"), (&dt0,))?;
    let off1 = tzinfo.call_method1(pyo3::intern!(py, "utcoffset"), (&dt1,))?;
    if read_offset_secs(watches, &off0)? != expected_offset
        || read_offset_secs(watches, &off1)? != expected_offset
    {
        return Err(Stop::NotMine);
    }
    Ok((dt0, dt1))
}

fn read_offset_secs(watches: &Watches, obj: &Bound<'_, PyAny>) -> Found<i64> {
    let py = obj.py();
    if !obj.get_type().is(&watches.timedelta_cls) {
        return Err(Stop::NotMine);
    }
    let usec: i64 = obj.getattr(pyo3::intern!(py, "microseconds"))?.extract()?;
    if usec != 0 {
        return Err(Stop::NotMine);
    }
    let days: i64 = obj.getattr(pyo3::intern!(py, "days"))?.extract()?;
    let secs: i64 = obj.getattr(pyo3::intern!(py, "seconds"))?.extract()?;
    days.checked_mul(86_400)
        .and_then(|d| d.checked_add(secs))
        .ok_or(Stop::NotMine)
}
