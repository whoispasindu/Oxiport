//! Python's dates and times.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::span::Span;
use crate::stop::{Outcome, Stop};
use crate::tongue::Tongue;

const FAR: i64 = 600_000;
const FIVE_MONTHS: i64 = 153;

/// The classes of Python's `datetime` module.
pub struct Clock {
    module: Py<PyDict>,
    datetime: Py<PyAny>,
    date: Py<PyAny>,
    delta: Py<PyAny>,
}

/// A class of the module, also while a test tool has put a class of its own in its place.
fn find_class(module: &Bound<'_, PyModule>, name: &str) -> PyResult<Py<PyAny>> {
    let found = module.getattr(name)?;
    for class in found.getattr("__mro__")?.try_iter()? {
        let class = class?;
        if class.getattr("__module__")?.eq("datetime")? {
            return Ok(class.unbind());
        }
    }
    Ok(found.unbind())
}

impl Clock {
    /// Loads the module, which the original also does only when it is needed.
    pub fn load(py: Python<'_>) -> PyResult<Self> {
        let module = py.import("datetime")?;
        Ok(Self {
            datetime: find_class(&module, "datetime")?,
            date: find_class(&module, "date")?,
            delta: module.getattr("timedelta")?.unbind(),
            module: module.dict().unbind(),
        })
    }

    /// Python's own `datetime` class, unless a program has put another one in its place, as test tools do.
    fn datetime<'py>(&self, py: Python<'py>) -> Outcome<&Bound<'py, PyAny>> {
        let found = self.module.bind(py).get_item(intern!(py, "datetime"))?;
        let datetime = self.datetime.bind(py);
        if found.is_some_and(|found| found.is(datetime)) {
            Ok(datetime)
        } else {
            Err(Stop::LeaveToPython)
        }
    }

    /// The contents of a `timedelta`.
    pub fn read_delta(&self, value: &Bound<'_, PyAny>) -> PyResult<Option<Span>> {
        if value.get_type().is(&self.delta) {
            Span::read(value).map(Some)
        } else {
            Ok(None)
        }
    }

    fn naive<'py>(&self, value: &Bound<'py, PyAny>) -> Outcome<Bound<'py, PyAny>> {
        let py = value.py();
        if value.getattr(intern!(py, "tzinfo"))?.is_none() {
            return Ok(value.clone());
        }
        let seconds = value.call_method0(intern!(py, "timestamp"))?;
        Ok(self
            .datetime(py)?
            .call_method1(intern!(py, "fromtimestamp"), (seconds,))?)
    }

    fn is_datetime(&self, value: &Bound<'_, PyAny>) -> bool {
        value.get_type().is(&self.datetime)
    }

    fn now<'py>(&self, when: &Bound<'py, PyAny>) -> Outcome<Bound<'py, PyAny>> {
        if when.is_none() {
            return Ok(self
                .datetime(when.py())?
                .call_method0(intern!(when.py(), "now"))?);
        }
        self.naive(when)
    }

    /// Makes sure that the span leads to a date that exists.
    pub fn check_reach(&self, span: &Span, when: &Bound<'_, PyAny>) -> Outcome<()> {
        self.datetime(when.py())?;
        if when.is_none() && span.days.abs() < FAR {
            Ok(())
        } else {
            Err(Stop::LeaveToPython)
        }
    }

    /// How long ago a `datetime` or `timedelta` was. `None` stands for other values.
    pub fn since(
        &self,
        value: &Bound<'_, PyAny>,
        when: &Bound<'_, PyAny>,
    ) -> Outcome<Option<Span>> {
        if let Some(span) = self.read_delta(value)? {
            self.check_reach(&span, when)?;
            return Ok(Some(span));
        }
        if !self.is_datetime(value) {
            return Ok(None);
        }
        if !when.is_none() && !self.is_datetime(when) {
            return Err(Stop::LeaveToPython);
        }
        let moment = self.naive(value)?;
        let gone = self.now(when)?.sub(&moment)?;
        Ok(Some(Span::read(&gone)?))
    }

    /// The day as a number, and today as a number in the same place.
    fn days(&self, value: &Bound<'_, PyAny>) -> Outcome<(i64, i64)> {
        let py = value.py();
        let ordinal = intern!(py, "toordinal");
        let datetime = self.datetime(py)?;
        let date = self.date.bind(py);
        if !self
            .module
            .bind(py)
            .get_item(intern!(py, "date"))?
            .is_some_and(|found| found.is(date))
        {
            return Err(Stop::LeaveToPython);
        }
        let zone = if self.is_datetime(value) {
            value.getattr(intern!(py, "tzinfo"))?
        } else if value.get_type().is(date) {
            py.None().into_bound(py)
        } else {
            return Err(Stop::LeaveToPython);
        };
        let today = if zone.is_none() {
            date.call_method0(intern!(py, "today"))?
        } else {
            datetime.call_method1(intern!(py, "now"), (zone,))?
        };
        Ok((
            value.call_method0(ordinal)?.extract()?,
            today.call_method0(ordinal)?.extract()?,
        ))
    }

    /// `naturalday`, and `naturaldate` if there is no format.
    pub fn name<'py>(
        &self,
        value: &Bound<'py, PyAny>,
        format: Option<&Bound<'py, PyAny>>,
        tongue: &Tongue<'py>,
    ) -> Outcome<Bound<'py, PyString>> {
        let py = value.py();
        let (day, today) = self.days(value)?;
        let message = match day - today {
            0 => intern!(py, "today"),
            1 => intern!(py, "tomorrow"),
            -1 => intern!(py, "yesterday"),
            distance => {
                let is_far = distance.abs() >= FIVE_MONTHS;
                let usual = if is_far {
                    intern!(py, "%b %d %Y")
                } else {
                    intern!(py, "%b %d")
                };
                let date = if self.is_datetime(value) {
                    value.call_method0(intern!(py, "date"))?
                } else {
                    value.clone()
                };
                let written = date
                    .call_method1(intern!(py, "strftime"), (format.unwrap_or(usual.as_any()),))?;
                return written.cast_into_exact().map_err(|_| Stop::LeaveToPython);
            }
        };
        tongue.string(message)
    }
}
