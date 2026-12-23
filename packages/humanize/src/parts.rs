//! Exact amounts of time, such as "2 days, 1 hour and 33.12 seconds".

use pyo3::prelude::*;
use pyo3::types::{PyFrozenSet, PyList, PySet, PyString, PyTuple};

use crate::calendar::Clock;
use crate::commas::group;
use crate::fixed::{Style, whole};
use crate::input::{EXACT, number, plain_text, text_of};
use crate::line::Line;
use crate::span::Span;
use crate::stop::{Outcome, Stop};
use crate::tongue::Place;

const UNITS: usize = 8;
const NAMES: [&str; UNITS] = [
    "microseconds",
    "milliseconds",
    "seconds",
    "minutes",
    "hours",
    "days",
    "months",
    "years",
];
const MESSAGES: [(&str, &str); UNITS] = [
    ("%d microsecond", "%d microseconds"),
    ("%d millisecond", "%d milliseconds"),
    ("%d second", "%d seconds"),
    ("%d minute", "%d minutes"),
    ("%d hour", "%d hours"),
    ("%d day", "%d days"),
    ("%d month", "%d months"),
    ("%d year", "%d years"),
];
const MILLISECONDS: usize = 1;
const SECONDS: usize = 2;
const MINUTES: usize = 3;
const HOURS: usize = 4;
const DAYS: usize = 5;
const MONTHS: usize = 6;
const YEARS: usize = 7;

/// Each unit that can overflow into the next one after rounding, with its limit.
const PROMOTIONS: [(usize, f64); 6] = [
    (MILLISECONDS, 1000.0),
    (SECONDS, 60.0),
    (MINUTES, 60.0),
    (HOURS, 24.0),
    (DAYS, 31.0),
    (MONTHS, 12.0),
];

/// Which units to show, and how to write the last one.
pub struct Choice {
    is_hidden: [bool; UNITS],
    least: usize,
    style: Style,
}

fn unit(name: &Bound<'_, PyAny>) -> Outcome<usize> {
    let name = text_of(plain_text(name)?)?;
    NAMES
        .iter()
        .position(|known| name.eq_ignore_ascii_case(known))
        .ok_or(Stop::LeaveToPython)
}

fn hidden_units(suppress: &Bound<'_, PyAny>) -> Outcome<[bool; UNITS]> {
    let mut is_hidden = [false; UNITS];
    let is_plain = suppress.is_exact_instance_of::<PyTuple>()
        || suppress.is_exact_instance_of::<PyList>()
        || suppress.is_exact_instance_of::<PySet>()
        || suppress.is_exact_instance_of::<PyFrozenSet>();
    if !is_plain {
        return Err(Stop::LeaveToPython);
    }
    if suppress.is_truthy()? {
        for name in suppress.try_iter()? {
            is_hidden[unit(&name?)?] = true;
        }
    }
    Ok(is_hidden)
}

impl Choice {
    /// Reads the arguments.
    pub fn read(
        minimum_unit: &Bound<'_, PyAny>,
        suppress: &Bound<'_, PyAny>,
        format: &Bound<'_, PyAny>,
    ) -> Outcome<Self> {
        let mut is_hidden = hidden_units(suppress)?;
        let wanted = unit(minimum_unit)?;
        let least = (wanted..UNITS)
            .find(|&unit| !is_hidden[unit])
            .ok_or(Stop::LeaveToPython)?;
        is_hidden[..least].fill(true);
        let style = Style::read(&text_of(plain_text(format)?)?).ok_or(Stop::LeaveToPython)?;
        Ok(Self {
            is_hidden,
            least,
            style,
        })
    }

    /// Takes as many of a unit out of the amount as fit, and drops the fraction of what is left. The smallest unit takes everything, with decimals.
    fn take(&self, amount: f64, size: f64, unit: usize) -> Outcome<(f64, f64)> {
        if unit == self.least {
            let rounded = self
                .style
                .apply(amount / size)
                .and_then(|short| short.to_float());
            return Ok((rounded.ok_or(Stop::LeaveToPython)?, 0.0));
        }
        if self.is_hidden[unit] {
            return Ok((0.0, amount));
        }
        let rest = amount % size;
        Ok((((amount - rest) / size).round(), rest.trunc()))
    }

    fn split(&self, span: &Span) -> Outcome<[f64; UNITS]> {
        let mut counts = [0.0; UNITS];
        let mut rest = span.days as f64;
        (counts[YEARS], rest) = self.take(rest, 365.0, YEARS)?;
        (counts[MONTHS], rest) = self.take(rest, 30.5, MONTHS)?;
        rest = rest * 86_400.0 + span.seconds as f64;
        (counts[DAYS], rest) = self.take(rest, 86_400.0, DAYS)?;
        (counts[HOURS], rest) = self.take(rest, 3600.0, HOURS)?;
        (counts[MINUTES], rest) = self.take(rest, 60.0, MINUTES)?;
        rest = rest * 1e6 + span.microseconds as f64;
        if rest > EXACT as f64 {
            return Err(Stop::LeaveToPython);
        }
        (counts[SECONDS], rest) = self.take(rest, 1e6, SECONDS)?;
        (counts[MILLISECONDS], rest) = self.take(rest, 1000.0, MILLISECONDS)?;
        counts[0] = rest;
        for (unit, limit) in PROMOTIONS {
            if counts[unit] >= limit && !self.is_hidden[unit + 1] {
                counts[unit] -= limit;
                counts[unit + 1] += 1.0;
            }
        }
        Ok(counts)
    }

    fn write(&self, count: f64, unit: usize, place: &Place<'_>, out: &mut Line) -> Outcome<()> {
        let (one, many) = MESSAGES[unit];
        let total = if 1.0 < count && count < 2.0 {
            2
        } else {
            count as i64
        };
        let message = place.tongue.plural(one, many, total)?;
        let written = if unit == self.least && count.fract() > 0.0 {
            self.style
                .apply(count)
                .ok_or(Stop::LeaveToPython)?
                .to_line()
        } else if unit == YEARS {
            group(&whole(count as i64), place.marks()?)?
        } else {
            whole(count as i64)
        };
        message.fill('d', written.read()?, out)
    }
}

/// The text around both values in a message such as `%s and %s`.
fn split_joint(message: &str) -> Outcome<(&str, &str, &str)> {
    let mut parts = message.split("%s");
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(before), Some(middle), Some(after), None) if message.matches('%').count() == 2 => {
            Ok((before, middle, after))
        }
        _ => Err(Stop::LeaveToPython),
    }
}

/// `precisedelta`. If years are the smallest unit, the original also shows the microseconds that are left.
pub fn describe<'py>(
    value: &Bound<'py, PyAny>,
    choice: &Choice,
    clock: &Clock,
    place: &Place<'py>,
) -> Outcome<Bound<'py, PyString>> {
    let py = value.py();
    let nothing = py.None().into_bound(py);
    let span = match clock.read_delta(value)? {
        Some(span) => span,
        None => Span::from_seconds(number(value)?)?,
    };
    clock.check_reach(&span, &nothing)?;
    let counts = choice.split(&span.abs())?;
    let is_open = choice.least == YEARS && counts[YEARS].fract() == 0.0;
    let last_unit = if is_open { 0 } else { choice.least };
    let is_shown = |&unit: &usize| {
        counts[unit] > 0.0
            || (unit == choice.least && counts[unit + 1..].iter().all(|&count| count <= 0.0))
    };
    let last = (last_unit..UNITS)
        .find(is_shown)
        .ok_or(Stop::LeaveToPython)?;
    let mut out = Line::new();
    let mut heads = (last + 1..UNITS).rev().filter(is_shown).peekable();
    if heads.peek().is_none() {
        choice.write(counts[last], last, place, &mut out)?;
        return out.finish(py);
    }
    let joint = place.tongue.text(py, "%s and %s")?;
    let joint = joint.read()?;
    let (before, middle, after) = split_joint(&joint)?;
    out.push(before);
    while let Some(unit) = heads.next() {
        choice.write(counts[unit], unit, place, &mut out)?;
        out.push(if heads.peek().is_some() { ", " } else { middle });
    }
    choice.write(counts[last], last, place, &mut out)?;
    out.push(after);
    out.finish(py)
}
