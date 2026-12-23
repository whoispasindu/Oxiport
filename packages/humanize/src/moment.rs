//! Rough amounts of time, such as "3 days" and "3 days ago".

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::calendar::Clock;
use crate::commas::group;
use crate::fixed::whole;
use crate::input::{Number, flag, number, plain_text, text_of, whole as whole_number};
use crate::line::Line;
use crate::span::Span;
use crate::stop::{Outcome, Stop};
use crate::tongue::Place;

/// The smallest unit to show.
#[derive(Clone, Copy, PartialEq)]
enum Least {
    Microseconds,
    Milliseconds,
    Seconds,
}

/// How to describe an amount of time: the arguments `months` and `minimum_unit`.
pub struct Manner {
    has_months: bool,
    least: Least,
}

impl Manner {
    /// Reads the arguments.
    pub fn read(months: &Bound<'_, PyAny>, minimum_unit: &Bound<'_, PyAny>) -> Outcome<Self> {
        let unit = text_of(plain_text(minimum_unit)?)?;
        let least = match &*unit {
            _ if unit.eq_ignore_ascii_case("seconds") => Least::Seconds,
            _ if unit.eq_ignore_ascii_case("milliseconds") => Least::Milliseconds,
            _ if unit.eq_ignore_ascii_case("microseconds") => Least::Microseconds,
            _ => return Err(Stop::LeaveToPython),
        };
        Ok(Self {
            has_months: flag(months)?,
            least,
        })
    }
}

/// Writes an amount of time in one language.
struct Writer<'a, 'py> {
    manner: &'a Manner,
    place: &'a Place<'py>,
    out: &'a mut Line,
}

fn nearest(amount: i64, unit: f64) -> i64 {
    (amount as f64 / unit).round_ties_even() as i64
}

impl Writer<'_, '_> {
    fn write(&mut self, message: &str) -> Outcome<()> {
        self.place
            .tongue
            .text(self.place.py, message)?
            .write(self.out)
    }

    fn write_count(&mut self, one: &str, many: &str, count: i64) -> Outcome<()> {
        self.place
            .tongue
            .plural(one, many, count)?
            .count(count, self.out)
    }

    fn write_below_a_second(&mut self, microseconds: i64) -> Outcome<()> {
        match self.manner.least {
            Least::Microseconds if microseconds < 1000 => {
                self.write_count("%d microsecond", "%d microseconds", microseconds)
            }
            Least::Seconds => self.write("a moment"),
            _ => self.write_count("%d millisecond", "%d milliseconds", microseconds / 1000),
        }
    }

    fn write_below_a_day(&mut self, span: &Span) -> Outcome<()> {
        let minutes = nearest(span.seconds, 60.0);
        let hours = nearest(span.seconds, 3600.0);
        match span.seconds {
            0 => self.write_below_a_second(span.microseconds),
            1 => self.write("a second"),
            2..60 => self.write_count("%d second", "%d seconds", span.seconds),
            60..3600 if minutes == 1 => self.write("a minute"),
            60..3600 if minutes == 60 => self.write("an hour"),
            60..3600 => self.write_count("%d minute", "%d minutes", minutes),
            _ if hours == 1 => self.write("an hour"),
            _ if hours == 24 => self.write("a day"),
            _ => self.write_count("%d hour", "%d hours", hours),
        }
    }

    fn write_below_a_year(&mut self, days: i64, months: i64) -> Outcome<()> {
        match months {
            _ if days == 1 => self.write("a day"),
            0 => self.write_count("%d day", "%d days", days),
            _ if !self.manner.has_months => self.write_count("%d day", "%d days", days),
            1 => self.write("a month"),
            12 => self.write("a year"),
            _ => self.write_count("%d month", "%d months", months),
        }
    }

    fn write_below_two_years(&mut self, days: i64, months: i64) -> Outcome<()> {
        match months {
            0 if days == 0 => self.write("a year"),
            1 if self.manner.has_months => self.write("1 year, 1 month"),
            12 if self.manner.has_months => self.write_count("%d year", "%d years", 2),
            1.. if self.manner.has_months => {
                self.write_count("1 year, %d month", "1 year, %d months", months)
            }
            _ => self.write_count("1 year, %d day", "1 year, %d days", days),
        }
    }

    fn write_years(&mut self, years: i64) -> Outcome<()> {
        let written = group(&whole(years), self.place.marks()?)?;
        self.place
            .tongue
            .plural("%d year", "%d years", years)?
            .fill('d', written.read()?, self.out)
    }

    fn write_span(&mut self, span: &Span) -> Outcome<()> {
        let days = span.days % 365;
        let months = nearest(days, 30.5);
        match span.days / 365 {
            0 if days == 0 => self.write_below_a_day(span),
            0 => self.write_below_a_year(days, months),
            1 => self.write_below_two_years(days, months),
            _ => self.write_years(nearest(span.days, 365.0)),
        }
    }
}

fn describe(span: Span, manner: &Manner, place: &Place<'_>) -> Outcome<Line> {
    let mut out = Line::new();
    Writer {
        manner,
        place,
        out: &mut out,
    }
    .write_span(&span.abs())?;
    Ok(out)
}

/// `naturaldelta`.
pub fn length<'py>(
    value: &Bound<'py, PyAny>,
    manner: &Manner,
    clock: &Clock,
    place: &Place<'py>,
) -> Outcome<Bound<'py, PyString>> {
    let span = match clock.read_delta(value)? {
        Some(span) => span,
        None if plain_text(value).is_ok() => {
            Span::from_seconds(Number::Whole(whole_number(value)?))?
        }
        None => Span::from_seconds(Number::Real(number(value)?.to_float()))?,
    };
    describe(span, manner, place)?.finish(place.py)
}

/// `naturaltime`.
pub fn distance<'py>(
    value: &Bound<'py, PyAny>,
    future: &Bound<'py, PyAny>,
    when: &Bound<'py, PyAny>,
    manner: &Manner,
    clock: &Clock,
    place: &Place<'py>,
) -> Outcome<Bound<'py, PyString>> {
    let (span, is_future) = if let Some(span) = clock.since(value, when)? {
        (span, span.days < 0)
    } else {
        let seconds = match number(value)? {
            Number::Real(seconds) => {
                Number::Whole(Number::Real(seconds.round_ties_even()).truncate()?)
            }
            whole => whole,
        };
        let span = Span::from_seconds(seconds)?;
        clock.check_reach(&span, when)?;
        (span, flag(future)?)
    };
    let length = describe(span, manner, place)?;
    let length = length.read()?;
    let tongue = &place.tongue;
    if length == tongue.text(place.py, "a moment")?.read()? {
        return tongue.string(intern!(place.py, "now"));
    }
    let message = if is_future { "%s from now" } else { "%s ago" };
    let mut out = Line::new();
    tongue
        .text(place.py, message)?
        .fill('s', length, &mut out)?;
    out.finish(place.py)
}
