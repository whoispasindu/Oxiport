//! Describing numbers.

use pyo3::prelude::*;
use pyo3::types::PyString;

use super::language::Language;
use super::source::{CARRIERS, Data, PLACES, TIME_ZONES, region_name};
use crate::check::{is_geographical, is_valid_in, kind_of, region_of};
use crate::metadata::{Kind, State};
use crate::number::Number;
use crate::parse::{UNKNOWN_REGION, parse};
use crate::stop::{Step, Stop};

const ARGENTINA: i64 = 54;

/// The digits after the plus sign, which only positive country codes have right after it.
fn digits_of(number: &Number) -> Step<String> {
    if number.national == 0 || number.country < 0 {
        return Err(Stop::Decline);
    }
    Ok(number.international_digits())
}

/// The description for the longest prefix that has one, like `_prefix_description_for_number`.
fn by_prefix<'py>(
    py: Python<'py>,
    data: &'static Data,
    number: &Number,
    language: &Language,
) -> Step<Option<Bound<'py, PyAny>>> {
    let digits = digits_of(number)?;
    let (source, longest) = data.current(py)?;
    for length in (1..=longest.min(digits.len())).rev() {
        let Some(found) = source.find(digits.get(..length).unwrap_or_default())? else {
            continue;
        };
        let name = language.choose(|language| found.get(py, language))?;
        if name.is_some() {
            return Ok(name);
        }
    }
    Ok(None)
}

fn text<'py>(py: Python<'py>, text: &str) -> Bound<'py, PyAny> {
    PyString::new(py, text).into_any()
}

/// Like `country_name_for_number`.
pub fn country_name<'py>(
    py: Python<'py>,
    state: &State,
    number: &Number,
    language: &str,
) -> Step<Bound<'py, PyAny>> {
    let regions = state
        .country(py, number.country)?
        .map_or(&[][..], |country| &country.regions);
    let mut valid = UNKNOWN_REGION;
    if let [only] = regions {
        valid = only;
    } else {
        for region in regions {
            if is_valid_in(py, state, number, region)? {
                if valid != UNKNOWN_REGION {
                    return Ok(text(py, ""));
                }
                valid = region;
            }
        }
    }
    Ok(text(py, &region_name(py, valid, language)?))
}

/// Like `description_for_valid_number`.
pub fn description_of_valid<'py>(
    py: Python<'py>,
    state: &State,
    number: &Number,
    language: &Language,
) -> Step<Bound<'py, PyAny>> {
    let region = region_of(py, state, number)?;
    if language.region.is_some() && language.region.as_deref() != region {
        let name = match region {
            Some(region) => region_name(py, region, &language.code)?,
            None => String::new(),
        };
        return Ok(text(py, &name));
    }
    let digits = number.national_significant();
    let found = match digits.strip_prefix(b"9") {
        Some(rest) if number.country == ARGENTINA => {
            let main = state.country(py, ARGENTINA)?.ok_or(Stop::Decline)?.main()?;
            let language = Language {
                region: Some(main.to_owned()),
                ..language.clone()
            };
            let rest: Vec<char> = rest.iter().map(|&digit| char::from(digit)).collect();
            match parse(py, state, &rest, Some(main), true) {
                Ok(fixed) => by_prefix(py, &PLACES, &fixed, &language)?,
                Err(Stop::Refuse(..)) => by_prefix(py, &PLACES, number, &language)?,
                Err(stop) => return Err(stop),
            }
        }
        _ => by_prefix(py, &PLACES, number, language)?,
    };
    match found {
        Some(found) if found.is_truthy()? => Ok(found),
        _ => country_name(py, state, number, &language.code),
    }
}

/// Like `description_for_number`.
pub fn description<'py>(
    py: Python<'py>,
    state: &State,
    number: &Number,
    language: &Language,
) -> Step<Bound<'py, PyAny>> {
    match kind_of(py, state, number)? {
        Kind::Unknown => Ok(text(py, "")),
        kind if is_geographical(kind, number.country) => {
            description_of_valid(py, state, number, language)
        }
        _ => country_name(py, state, number, &language.code),
    }
}

/// Like `name_for_valid_number`.
pub fn carrier_name<'py>(
    py: Python<'py>,
    number: &Number,
    language: &Language,
) -> Step<Bound<'py, PyAny>> {
    let name = by_prefix(py, &CARRIERS, number, language)?;
    Ok(name.unwrap_or_else(|| text(py, "")))
}

fn zones_by_prefix<'py>(
    py: Python<'py>,
    digits: &str,
    longer_by: usize,
) -> Step<Bound<'py, PyAny>> {
    let (source, longest) = TIME_ZONES.current(py)?;
    for length in (1..=longest).rev() {
        let prefix = digits.get(..length + longer_by).unwrap_or(digits);
        if let Some(found) = source.find(prefix)? {
            return found.time_zones(py);
        }
    }
    let module = py.import("oxiport_phonenumbers.timezone")?;
    Ok(module.getattr("_UNKNOWN_TIME_ZONE_LIST")?)
}

/// Like `time_zones_for_geographical_number`.
pub fn time_zones_of_geographical<'py>(
    py: Python<'py>,
    number: &Number,
) -> Step<Bound<'py, PyAny>> {
    zones_by_prefix(py, &digits_of(number)?, 0)
}

/// Like `time_zones_for_number`.
pub fn time_zones<'py>(py: Python<'py>, state: &State, number: &Number) -> Step<Bound<'py, PyAny>> {
    match kind_of(py, state, number)? {
        Kind::Unknown => {
            let module = py.import("oxiport_phonenumbers.timezone")?;
            Ok(module.getattr("_UNKNOWN_TIME_ZONE_LIST")?)
        }
        kind if is_geographical(kind, number.country) => time_zones_of_geographical(py, number),
        _ => zones_by_prefix(py, &number.country.to_string(), 1),
    }
}
