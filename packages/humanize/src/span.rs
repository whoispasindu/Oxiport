//! Amounts of time.

use pyo3::intern;
use pyo3::prelude::*;

use crate::input::Number;
use crate::stop::{Outcome, Stop};

const DAY: i64 = 86_400;
const SECOND: i64 = 1_000_000;
const MOST_DAYS: i64 = 999_999_999;
const MOST_SECONDS: f64 = 1e14;

/// The parts of a `timedelta`: the seconds and microseconds are never negative.
#[derive(Clone, Copy)]
pub struct Span {
    pub days: i64,
    pub seconds: i64,
    pub microseconds: i64,
}

impl Span {
    /// Reads a `timedelta`.
    pub fn read(delta: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = delta.py();
        Ok(Self {
            days: delta.getattr(intern!(py, "days"))?.extract()?,
            seconds: delta.getattr(intern!(py, "seconds"))?.extract()?,
            microseconds: delta.getattr(intern!(py, "microseconds"))?.extract()?,
        })
    }

    /// The same as `timedelta(seconds=...)`.
    pub fn from_seconds(seconds: Number) -> Outcome<Self> {
        let (whole, rest) = match seconds {
            Number::Whole(seconds) => (seconds, 0),
            Number::Real(seconds) if seconds.abs() < MOST_SECONDS => (
                seconds.trunc() as i64,
                (seconds.fract() * SECOND as f64).round_ties_even() as i64,
            ),
            Number::Real(_) => return Err(Stop::LeaveToPython),
        };
        let whole = whole
            .checked_add(rest.div_euclid(SECOND))
            .ok_or(Stop::LeaveToPython)?;
        let days = whole.div_euclid(DAY);
        if days.abs() > MOST_DAYS {
            return Err(Stop::LeaveToPython);
        }
        Ok(Self {
            days,
            seconds: whole.rem_euclid(DAY),
            microseconds: rest.rem_euclid(SECOND),
        })
    }

    /// The same length of time without a sign.
    pub fn abs(self) -> Self {
        if self.days >= 0 {
            return self;
        }
        let borrowed = i64::from(self.microseconds > 0);
        let microseconds = borrowed * SECOND - self.microseconds;
        let seconds = -self.seconds - borrowed;
        let days = -self.days - i64::from(seconds < 0);
        Self {
            days,
            seconds: seconds.rem_euclid(DAY),
            microseconds,
        }
    }
}
