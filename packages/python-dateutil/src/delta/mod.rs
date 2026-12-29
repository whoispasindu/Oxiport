//! Python bindings for the `relativedelta` fast paths.

mod add;
mod diff;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::delta::add::{DeltaFields, add_to_date, add_to_datetime};
use crate::delta::diff::diff_walls;
use crate::dt::{DtClasses, WallTime, exact_i64, exact_opt_i64};
use crate::guard::Guard;
use crate::stop::{Found, Stop, finish};

type DiffTuple = (i64, i64, i64, i64, i64, i64, i64, i64);

#[derive(Debug)]
struct DeltaCore {
    guard: Guard,
    dt: DtClasses,
    rd_cls: Py<PyAny>,
    weekday_cls: Py<PyAny>,
}

/// Fast path for `oxiport_dateutil.relativedelta`.
#[pyclass(module = "oxiport_dateutil._core")]
#[derive(Debug)]
pub struct Deltas(Option<DeltaCore>);

#[pymethods]
impl Deltas {
    #[new]
    fn new(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = module.py();
        let rd_cls = module.getattr("relativedelta")?;
        let weekday_cls = module.getattr("weekday")?;
        let guard = Guard::new(
            same,
            &[
                (
                    module.clone(),
                    &[
                        "datetime",
                        "calendar",
                        "operator",
                        "relativedelta",
                        "weekday",
                        "_sign",
                    ],
                ),
                (
                    rd_cls.clone(),
                    &["__init__", "__add__", "__radd__", "_set_months", "_fix"],
                ),
                (weekday_cls.clone(), &["__slots__"]),
            ],
        )?;
        Ok(Self(Some(DeltaCore {
            guard,
            dt: DtClasses::new(py)?,
            rd_cls: rd_cls.unbind(),
            weekday_cls: weekday_cls.unbind(),
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.guard.traverse(&visit)?;
            core.dt.traverse(&visit)?;
            visit.call(&core.rd_cls)?;
            visit.call(&core.weekday_cls)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Adds a `relativedelta` to an exact `datetime.datetime` or `datetime.date`.
    fn add<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        other: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.core().and_then(|c| c.add(me, other)))
    }

    /// Computes the normalized difference between two exact dates or datetimes.
    fn diff(
        &self,
        me: &Bound<'_, PyAny>,
        dt1: &Bound<'_, PyAny>,
        dt2: &Bound<'_, PyAny>,
    ) -> PyResult<Option<DiffTuple>> {
        finish(self.core().and_then(|c| c.diff(me, dt1, dt2)))
    }
}

impl Deltas {
    fn core(&self) -> Found<&DeltaCore> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl DeltaCore {
    fn check(&self, py: Python<'_>, me: &Bound<'_, PyAny>) -> Found<()> {
        if !me.get_type().is(&self.rd_cls) {
            return Err(Stop::NotMine);
        }
        self.guard.check(py)?;
        self.dt.check_module(py, true, true, false, true)
    }

    fn read_weekday(&self, obj: &Bound<'_, PyAny>) -> Found<Option<(i64, i64)>> {
        if obj.is_none() {
            return Ok(None);
        }
        if !obj.get_type().is(&self.weekday_cls) {
            return Err(Stop::NotMine);
        }
        let py = obj.py();
        let wd = exact_i64(
            &obj.getattr(intern!(py, "weekday"))
                .map_err(|_| Stop::NotMine)?,
        )?;
        let n_raw = exact_opt_i64(&obj.getattr(intern!(py, "n")).map_err(|_| Stop::NotMine)?)?;
        let nth = match n_raw {
            Some(n) if n != 0 => n,
            _ => 1,
        };
        Ok(Some((wd, nth)))
    }

    fn read_fields(&self, me: &Bound<'_, PyAny>) -> Found<DeltaFields> {
        let py = me.py();
        let has_time = exact_i64(&attr(me, intern!(py, "_has_time"))?)? != 0;
        Ok(DeltaFields {
            years: exact_i64(&attr(me, intern!(py, "years"))?)?,
            months: exact_i64(&attr(me, intern!(py, "months"))?)?,
            days: exact_i64(&attr(me, intern!(py, "days"))?)?,
            leapdays: exact_i64(&attr(me, intern!(py, "leapdays"))?)?,
            hours: exact_i64(&attr(me, intern!(py, "hours"))?)?,
            minutes: exact_i64(&attr(me, intern!(py, "minutes"))?)?,
            seconds: exact_i64(&attr(me, intern!(py, "seconds"))?)?,
            microseconds: exact_i64(&attr(me, intern!(py, "microseconds"))?)?,
            year: exact_opt_i64(&attr(me, intern!(py, "year"))?)?,
            month: exact_opt_i64(&attr(me, intern!(py, "month"))?)?,
            day: exact_opt_i64(&attr(me, intern!(py, "day"))?)?,
            weekday: self.read_weekday(&attr(me, intern!(py, "weekday"))?)?,
            hour: exact_opt_i64(&attr(me, intern!(py, "hour"))?)?,
            minute: exact_opt_i64(&attr(me, intern!(py, "minute"))?)?,
            second: exact_opt_i64(&attr(me, intern!(py, "second"))?)?,
            microsecond: exact_opt_i64(&attr(me, intern!(py, "microsecond"))?)?,
            has_time,
        })
    }

    fn add<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        other: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyAny>> {
        let py = me.py();
        self.check(py, me)?;
        if self.dt.is_exact_datetime(other) {
            let fields = self.read_fields(me)?;
            let parts = self.dt.read_datetime(other)?;
            let out = add_to_datetime(&fields, parts.wall).ok_or(Stop::NotMine)?;
            return Ok(self.dt.make_datetime(py, out, parts.tzinfo.as_ref(), 0)?);
        }
        if self.dt.is_exact_date(other) {
            let fields = self.read_fields(me)?;
            let parts = self.dt.read_date(other)?;
            if fields.has_time {
                let wall = date_to_wall(parts.year, parts.month, parts.day);
                let out = add_to_datetime(&fields, wall).ok_or(Stop::NotMine)?;
                return Ok(self.dt.make_datetime(py, out, None, 0)?);
            }
            let out = add_to_date(&fields, parts).ok_or(Stop::NotMine)?;
            return Ok(self.dt.make_date(py, out)?);
        }
        Err(Stop::NotMine)
    }

    fn diff(
        &self,
        me: &Bound<'_, PyAny>,
        dt1: &Bound<'_, PyAny>,
        dt2: &Bound<'_, PyAny>,
    ) -> Found<DiffTuple> {
        let py = me.py();
        self.check(py, me)?;
        let dict_obj = me.getattr(intern!(py, "__dict__"))?;
        let dict = dict_obj.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
        if !dict.is_empty() {
            return Err(Stop::NotMine);
        }
        let (w1, w2) = if self.dt.is_exact_datetime(dt1) && self.dt.is_exact_datetime(dt2) {
            let p1 = self.dt.read_datetime(dt1)?;
            let p2 = self.dt.read_datetime(dt2)?;
            let same_tz = match (&p1.tzinfo, &p2.tzinfo) {
                (None, None) => true,
                (Some(a), Some(b)) => a.is(b),
                _ => false,
            };
            if !same_tz {
                return Err(Stop::NotMine);
            }
            (p1.wall, p2.wall)
        } else if self.dt.is_exact_date(dt1) && self.dt.is_exact_date(dt2) {
            let d1 = self.dt.read_date(dt1)?;
            let d2 = self.dt.read_date(dt2)?;
            (
                date_to_wall(d1.year, d1.month, d1.day),
                date_to_wall(d2.year, d2.month, d2.day),
            )
        } else {
            return Err(Stop::NotMine);
        };
        let r = diff_walls(w1, w2).ok_or(Stop::NotMine)?;
        Ok((
            r.years,
            r.months,
            r.days,
            r.hours,
            r.minutes,
            r.seconds,
            r.microseconds,
            r.has_time,
        ))
    }
}

fn date_to_wall(year: i32, month: u8, day: u8) -> WallTime {
    WallTime {
        year,
        month,
        day,
        hour: 0,
        minute: 0,
        second: 0,
        microsecond: 0,
    }
}

fn attr<'py>(me: &Bound<'py, PyAny>, name: &Bound<'py, PyString>) -> Found<Bound<'py, PyAny>> {
    me.getattr(name).map_err(|_| Stop::NotMine)
}
