//! Abi3-safe access to Python `datetime` classes and exact primitive type checks.

use std::borrow::Cow;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyInt, PyString};

use crate::stop::{Found, Stop};

/// Saved references to the real `datetime` module and its classes.
#[derive(Debug)]
pub struct DtClasses {
    pub module: Py<PyAny>,
    pub datetime: Py<PyAny>,
    pub date: Py<PyAny>,
    pub time: Py<PyAny>,
    pub timedelta: Py<PyAny>,
    real: bool,
}

/// Pure wall-clock date and time components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct WallTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub microsecond: u32,
}

/// Decomposed parts of an exact Python `datetime.datetime`.
#[derive(Debug)]
pub struct DtParts<'py> {
    pub wall: WallTime,
    pub fold: u8,
    pub tzinfo: Option<Bound<'py, PyAny>>,
}

/// Decomposed parts of an exact Python `datetime.date`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateParts {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

/// Decomposed parts of an exact Python `datetime.time`.
#[derive(Debug)]
pub struct TimeParts<'py> {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub microsecond: u32,
    pub fold: u8,
    pub tzinfo: Option<Bound<'py, PyAny>>,
}

impl DtClasses {
    /// Captures the `datetime` module and its real classes at initialization time.
    pub fn new(py: Python<'_>) -> PyResult<Self> {
        let module = py.import("datetime")?;
        let datetime = module.getattr("datetime")?;
        let date = module.getattr("date")?;
        let time = module.getattr("time")?;
        let timedelta = module.getattr("timedelta")?;
        let real = is_builtin_dt(&datetime)?
            && is_builtin_dt(&date)?
            && is_builtin_dt(&time)?
            && is_builtin_dt(&timedelta)?;
        Ok(Self {
            module: module.into_any().unbind(),
            datetime: datetime.unbind(),
            date: date.unbind(),
            time: time.unbind(),
            timedelta: timedelta.unbind(),
            real,
        })
    }

    /// Clones references using Python's reference counting.
    pub fn clone_ref(&self, py: Python<'_>) -> Self {
        Self {
            module: self.module.clone_ref(py),
            datetime: self.datetime.clone_ref(py),
            date: self.date.clone_ref(py),
            time: self.time.clone_ref(py),
            timedelta: self.timedelta.clone_ref(py),
            real: self.real,
        }
    }

    /// Checks that the `datetime` module attributes used by a path have not been replaced.
    pub fn check_module(
        &self,
        py: Python<'_>,
        check_dt: bool,
        check_date: bool,
        check_time: bool,
        check_td: bool,
    ) -> Found<()> {
        if !self.real {
            return Err(Stop::NotMine);
        }
        let m = self.module.bind(py);
        if check_dt && !m.getattr(intern!(py, "datetime"))?.is(&self.datetime) {
            return Err(Stop::NotMine);
        }
        if check_date && !m.getattr(intern!(py, "date"))?.is(&self.date) {
            return Err(Stop::NotMine);
        }
        if check_time && !m.getattr(intern!(py, "time"))?.is(&self.time) {
            return Err(Stop::NotMine);
        }
        if check_td && !m.getattr(intern!(py, "timedelta"))?.is(&self.timedelta) {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    /// Returns whether the captured classes are the genuine built-in `datetime` types.
    pub fn is_real(&self) -> bool {
        self.real
    }

    /// Returns whether `obj` is an exact `datetime.datetime`.
    pub fn is_exact_datetime(&self, obj: &Bound<'_, PyAny>) -> bool {
        self.real && obj.get_type().is(&self.datetime)
    }

    /// Returns whether `obj` is an exact `datetime.date`.
    pub fn is_exact_date(&self, obj: &Bound<'_, PyAny>) -> bool {
        self.real && obj.get_type().is(&self.date)
    }

    /// Returns whether `obj` is an exact `datetime.time`.
    pub fn is_exact_time(&self, obj: &Bound<'_, PyAny>) -> bool {
        self.real && obj.get_type().is(&self.time)
    }

    /// Reads an exact `datetime.datetime` into `DtParts`.
    pub fn read_datetime<'py>(&self, obj: &Bound<'py, PyAny>) -> Found<DtParts<'py>> {
        if !self.is_exact_datetime(obj) {
            return Err(Stop::NotMine);
        }
        let py = obj.py();
        let tz_obj = obj.getattr(intern!(py, "tzinfo"))?;
        let tzinfo = if tz_obj.is_none() { None } else { Some(tz_obj) };
        let wall = WallTime {
            year: obj.getattr(intern!(py, "year"))?.extract()?,
            month: obj.getattr(intern!(py, "month"))?.extract()?,
            day: obj.getattr(intern!(py, "day"))?.extract()?,
            hour: obj.getattr(intern!(py, "hour"))?.extract()?,
            minute: obj.getattr(intern!(py, "minute"))?.extract()?,
            second: obj.getattr(intern!(py, "second"))?.extract()?,
            microsecond: obj.getattr(intern!(py, "microsecond"))?.extract()?,
        };
        Ok(DtParts {
            wall,
            fold: obj.getattr(intern!(py, "fold"))?.extract()?,
            tzinfo,
        })
    }

    /// Reads an exact `datetime.date` into `DateParts`.
    pub fn read_date(&self, obj: &Bound<'_, PyAny>) -> Found<DateParts> {
        if !self.is_exact_date(obj) {
            return Err(Stop::NotMine);
        }
        let py = obj.py();
        Ok(DateParts {
            year: obj.getattr(intern!(py, "year"))?.extract()?,
            month: obj.getattr(intern!(py, "month"))?.extract()?,
            day: obj.getattr(intern!(py, "day"))?.extract()?,
        })
    }

    /// Reads an exact `datetime.time` into `TimeParts`.
    pub fn read_time<'py>(&self, obj: &Bound<'py, PyAny>) -> Found<TimeParts<'py>> {
        if !self.is_exact_time(obj) {
            return Err(Stop::NotMine);
        }
        let py = obj.py();
        let tz_obj = obj.getattr(intern!(py, "tzinfo"))?;
        let tzinfo = if tz_obj.is_none() { None } else { Some(tz_obj) };
        Ok(TimeParts {
            hour: obj.getattr(intern!(py, "hour"))?.extract()?,
            minute: obj.getattr(intern!(py, "minute"))?.extract()?,
            second: obj.getattr(intern!(py, "second"))?.extract()?,
            microsecond: obj.getattr(intern!(py, "microsecond"))?.extract()?,
            fold: obj.getattr(intern!(py, "fold"))?.extract()?,
            tzinfo,
        })
    }

    /// Builds a Python `datetime.datetime` from wall-clock components, optional `tzinfo`, and `fold`.
    pub fn make_datetime<'py>(
        &self,
        py: Python<'py>,
        wall: WallTime,
        tzinfo: Option<&Bound<'py, PyAny>>,
        fold: u8,
    ) -> PyResult<Bound<'py, PyAny>> {
        let cls = self.datetime.bind(py);
        if fold == 1 {
            let kwargs = PyDict::new(py);
            kwargs.set_item(intern!(py, "fold"), 1u8)?;
            let tz_arg = match tzinfo {
                Some(tz) => tz.clone(),
                None => py.None().into_bound(py),
            };
            cls.call(
                (
                    wall.year,
                    wall.month,
                    wall.day,
                    wall.hour,
                    wall.minute,
                    wall.second,
                    wall.microsecond,
                    tz_arg,
                ),
                Some(&kwargs),
            )
        } else if let Some(tz) = tzinfo {
            cls.call1((
                wall.year,
                wall.month,
                wall.day,
                wall.hour,
                wall.minute,
                wall.second,
                wall.microsecond,
                tz,
            ))
        } else {
            cls.call1((
                wall.year,
                wall.month,
                wall.day,
                wall.hour,
                wall.minute,
                wall.second,
                wall.microsecond,
            ))
        }
    }

    /// Builds a Python `datetime.date`.
    pub fn make_date<'py>(&self, py: Python<'py>, date: DateParts) -> PyResult<Bound<'py, PyAny>> {
        self.date.bind(py).call1((date.year, date.month, date.day))
    }

    /// Builds a Python `datetime.time`.
    pub fn make_time<'py>(
        &self,
        py: Python<'py>,
        hour: u8,
        minute: u8,
        second: u8,
        microsecond: u32,
        tzinfo: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let cls = self.time.bind(py);
        if let Some(tz) = tzinfo {
            cls.call1((hour, minute, second, microsecond, tz))
        } else {
            cls.call1((hour, minute, second, microsecond))
        }
    }

    /// Visits all held Python objects for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.module)?;
        visit.call(&self.datetime)?;
        visit.call(&self.date)?;
        visit.call(&self.time)?;
        visit.call(&self.timedelta)?;
        Ok(())
    }
}

fn is_builtin_dt(cls: &Bound<'_, PyAny>) -> PyResult<bool> {
    let module = cls.getattr("__module__")?;
    let Ok(name) = module.cast_exact::<PyString>() else {
        return Ok(false);
    };
    Ok(matches!(name.to_cow(), Ok(s) if s == "datetime"))
}

/// Extracts an exact Python `int` (rejecting `bool` and subclasses) into `i64`.
pub fn exact_i64(obj: &Bound<'_, PyAny>) -> Found<i64> {
    obj.cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<i64>()
        .map_err(|_| Stop::NotMine)
}

/// Extracts an exact Python `int` (rejecting `bool` and subclasses) into `i32`.
pub fn exact_i32(obj: &Bound<'_, PyAny>) -> Found<i32> {
    obj.cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<i32>()
        .map_err(|_| Stop::NotMine)
}

/// Extracts `None` or an exact Python `int` into `Option<i64>`.
pub fn exact_opt_i64(obj: &Bound<'_, PyAny>) -> Found<Option<i64>> {
    if obj.is_none() {
        Ok(None)
    } else {
        Ok(Some(exact_i64(obj)?))
    }
}

/// Extracts an exact Python `bool`.
pub fn exact_bool(obj: &Bound<'_, PyAny>) -> Found<bool> {
    Ok(obj
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true())
}

/// Extracts an exact ASCII Python `str`, declining subclasses and non-ASCII text.
pub fn exact_ascii<'a>(obj: &'a Bound<'_, PyAny>) -> Found<Cow<'a, str>> {
    let s = obj
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?
        .to_cow()
        .map_err(|_| Stop::NotMine)?;
    if !s.is_ascii() {
        return Err(Stop::NotMine);
    }
    Ok(s)
}
