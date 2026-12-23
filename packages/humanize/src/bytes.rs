//! File sizes.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};

use crate::fixed::{Style, whole};
use crate::input::{flag, number_or_text, plain_text, text_of};
use crate::line::Line;
use crate::logs::Powers;
use crate::stop::{Outcome, Stop};
use crate::tongue::Place;

const SUFFIXES: i32 = 10;

/// The arguments of `naturalsize`.
pub struct Request<'py> {
    pub value: Bound<'py, PyAny>,
    pub binary: Bound<'py, PyAny>,
    pub gnu: Bound<'py, PyAny>,
    pub format: Bound<'py, PyAny>,
    pub suffixes: Bound<'py, PyDict>,
}

/// The powers of 1000 and of 1024.
pub struct Bases {
    decimal: Powers,
    binary: Powers,
}

impl Bases {
    /// Asks Python for its logarithms.
    pub fn new(py: Python<'_>) -> PyResult<Self> {
        Ok(Self {
            decimal: Powers::of_size(py, 1000)?,
            binary: Powers::of_size(py, 1024)?,
        })
    }
}

fn suffixes<'py>(
    request: &Request<'py>,
    is_gnu: bool,
    is_binary: bool,
) -> Outcome<Bound<'py, PyAny>> {
    let py = request.value.py();
    let kind = match (is_gnu, is_binary) {
        (true, _) => intern!(py, "gnu"),
        (_, true) => intern!(py, "binary"),
        _ => intern!(py, "decimal"),
    };
    request.suffixes.get_item(kind)?.ok_or(Stop::LeaveToPython)
}

fn suffix<'py>(suffixes: &Bound<'py, PyAny>, index: usize) -> Outcome<Bound<'py, PyString>> {
    let is_plain =
        suffixes.is_exact_instance_of::<PyTuple>() || suffixes.is_exact_instance_of::<PyString>();
    if !is_plain || suffixes.len()? != SUFFIXES as usize {
        return Err(Stop::LeaveToPython);
    }
    Ok(plain_text(&suffixes.get_item(index)?)?.clone())
}

fn few(size: f64, is_gnu: bool, place: &Place<'_>) -> Outcome<Line> {
    let count = size as i64;
    if is_gnu {
        let mut out = whole(count);
        out.push("B");
        return Ok(out);
    }
    let mut out = Line::new();
    let message = if size.abs() == 1.0 {
        "%d Byte"
    } else {
        "%d Bytes"
    };
    place
        .tongue
        .text(place.py, message)?
        .count(count, &mut out)?;
    Ok(out)
}

/// `naturalsize`.
pub fn describe<'py>(
    request: &Request<'py>,
    bases: &Bases,
    place: &Place<'py>,
) -> Outcome<Bound<'py, PyString>> {
    let size = number_or_text(&request.value)?.to_float();
    let (is_binary, is_gnu) = (flag(&request.binary)?, flag(&request.gnu)?);
    let (base, powers) = if is_gnu || is_binary {
        (1024, &bases.binary)
    } else {
        (1000, &bases.decimal)
    };
    let suffixes = suffixes(request, is_gnu, is_binary)?;
    if size.abs() < f64::from(base) {
        return few(size, is_gnu, place)?.finish(place.py);
    }
    let style = Style::read(&text_of(plain_text(&request.format)?)?).ok_or(Stop::LeaveToPython)?;
    let mut exponent = powers.exponent(size.abs())?.clamp(0, SUFFIXES);
    let scale = |exponent: i32| {
        style
            .apply(size / powers.power(exponent)?)
            .ok_or(Stop::LeaveToPython)
    };
    let mut written = scale(exponent)?;
    if exponent < SUFFIXES && written.reaches(base as u128) {
        exponent += 1;
        written = scale(exponent)?;
    }
    let index = usize::try_from(exponent - 1).map_err(|_| Stop::LeaveToPython)?;
    let mut out = written.to_line();
    if !is_gnu {
        out.push(" ");
    }
    let unit = place.tongue.string(&suffix(&suffixes, index)?)?;
    out.push(&text_of(&unit)?);
    out.finish(place.py)
}
