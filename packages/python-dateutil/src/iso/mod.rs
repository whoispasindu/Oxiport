//! Python bindings for the ISO-8601 parser fast path.

mod date;
mod decode;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyString};

use crate::dt::DtClasses;
use crate::guard::Guard;
use crate::iso::date::parse_date;
use crate::iso::decode::{TzSpec, parse_datetime, parse_time, parse_tz};
use crate::stop::{Found, Stop, finish};

#[derive(Debug)]
struct IsoCore {
    guard: Guard,
    dt: DtClasses,
    isoparser_cls: Py<PyAny>,
    tz_utc: Py<PyAny>,
    tzoffset_cls: Py<PyAny>,
}

/// Fast path for `oxiport_dateutil.parser.isoparser`.
#[pyclass(module = "oxiport_dateutil._core")]
#[derive(Debug)]
pub struct Iso(Option<IsoCore>);

#[pymethods]
impl Iso {
    #[new]
    fn new(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = module.py();
        let isoparser_cls = module.getattr("isoparser")?;
        let tz_mod = module.getattr("tz")?;
        let tz_utc = tz_mod.getattr("UTC")?;
        let tzoffset_cls = tz_mod.getattr("tzoffset")?;
        let guard = Guard::new(
            same,
            &[
                (
                    module.clone(),
                    &[
                        "datetime",
                        "timedelta",
                        "time",
                        "date",
                        "calendar",
                        "tz",
                        "isoparser",
                    ],
                ),
                (tz_mod, &["UTC", "tzoffset"]),
                (
                    isoparser_cls.clone(),
                    &[
                        "_DATE_SEP",
                        "_TIME_SEP",
                        "_FRACTION_REGEX",
                        "_parse_digits",
                        "_parse_isodate",
                        "_parse_isodate_common",
                        "_parse_isodate_uncommon",
                        "_calculate_weekdate",
                        "_parse_isotime",
                        "_parse_tzstr",
                    ],
                ),
            ],
        )?;
        Ok(Self(Some(IsoCore {
            guard,
            dt: DtClasses::new(py)?,
            isoparser_cls: isoparser_cls.unbind(),
            tz_utc: tz_utc.unbind(),
            tzoffset_cls: tzoffset_cls.unbind(),
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.guard.traverse(&visit)?;
            core.dt.traverse(&visit)?;
            visit.call(&core.isoparser_cls)?;
            visit.call(&core.tz_utc)?;
            visit.call(&core.tzoffset_cls)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Parses an ISO-8601 datetime string or bytes into `datetime.datetime`.
    fn isoparse<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        dt_str: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.core().and_then(|c| c.isoparse(me, dt_str)))
    }

    /// Parses an ISO-8601 date string or bytes into `datetime.date`.
    fn parse_isodate<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        datestr: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.core().and_then(|c| c.parse_isodate(me, datestr)))
    }

    /// Parses an ISO-8601 time string or bytes into `datetime.time`.
    fn parse_isotime<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        timestr: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.core().and_then(|c| c.parse_isotime(me, timestr)))
    }

    /// Parses an ISO-8601 timezone string or bytes into `tzutc` or `tzoffset`.
    fn parse_tzstr<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        tzstr: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.core().and_then(|c| c.parse_tzstr(me, tzstr)))
    }
}

impl Iso {
    fn core(&self) -> Found<&IsoCore> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl IsoCore {
    fn check_self(&self, me: &Bound<'_, PyAny>) -> Found<Option<u8>> {
        if !self.dt.is_real() || !me.get_type().is(&self.isoparser_cls) {
            return Err(Stop::NotMine);
        }
        let py = me.py();
        self.guard.check(py)?;
        let dict_obj = me.getattr(intern!(py, "__dict__"))?;
        let dict = dict_obj.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
        if dict.len() != 1 {
            return Err(Stop::NotMine);
        }
        let sep = dict.get_item(intern!(py, "_sep"))?.ok_or(Stop::NotMine)?;
        if sep.is_none() {
            return Ok(None);
        }
        let bytes = sep
            .cast_exact::<PyBytes>()
            .map_err(|_| Stop::NotMine)?
            .as_bytes();
        match bytes {
            [b] => Ok(Some(*b)),
            _ => Err(Stop::NotMine),
        }
    }

    fn build_tz<'py>(&self, py: Python<'py>, spec: TzSpec) -> PyResult<Bound<'py, PyAny>> {
        match spec {
            TzSpec::Utc => Ok(self.tz_utc.bind(py).clone()),
            TzSpec::Offset(secs) => self.tzoffset_cls.bind(py).call1((py.None(), secs)),
        }
    }

    fn isoparse<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        dt_str: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyAny>> {
        let sep = self.check_self(me)?;
        let (wall, tz_spec) = with_iso_bytes(dt_str, |bytes| parse_datetime(bytes, sep))?;
        let py = me.py();
        let tz = tz_spec.map(|spec| self.build_tz(py, spec)).transpose()?;
        Ok(self.dt.make_datetime(py, wall, tz.as_ref(), 0)?)
    }

    fn parse_isodate<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        datestr: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyAny>> {
        self.check_self(me)?;
        let date = with_iso_bytes(datestr, |bytes| {
            let (date, pos) = parse_date(bytes)?;
            (pos == bytes.len()).then_some(date)
        })?;
        Ok(self.dt.make_date(me.py(), date)?)
    }

    fn parse_isotime<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        timestr: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyAny>> {
        self.check_self(me)?;
        let t = with_iso_bytes(timestr, parse_time)?;
        let py = me.py();
        let hour = if t.hour == 24 { 0 } else { t.hour };
        let tz = t.tz.map(|spec| self.build_tz(py, spec)).transpose()?;
        Ok(self
            .dt
            .make_time(py, hour, t.minute, t.second, t.microsecond, tz.as_ref())?)
    }

    fn parse_tzstr<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        tzstr: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyAny>> {
        self.check_self(me)?;
        let spec = with_iso_bytes(tzstr, parse_tz)?;
        Ok(self.build_tz(me.py(), spec)?)
    }
}

fn with_iso_bytes<T>(obj: &Bound<'_, PyAny>, f: impl FnOnce(&[u8]) -> Option<T>) -> Found<T> {
    if let Ok(s) = obj.cast_exact::<PyString>() {
        let cow = s.to_cow().map_err(|_| Stop::NotMine)?;
        if !cow.is_ascii() {
            return Err(Stop::NotMine);
        }
        return f(cow.as_bytes()).ok_or(Stop::NotMine);
    }
    if let Ok(b) = obj.cast_exact::<PyBytes>() {
        return f(b.as_bytes()).ok_or(Stop::NotMine);
    }
    Err(Stop::NotMine)
}
