//! Whether two numbers are the same.

use pyo3::prelude::*;

use crate::metadata::State;
use crate::number::Number;
use crate::parse::{UNKNOWN_REGION, parse};
use crate::stop::{Refusal, Step, Stop};

/// How well two numbers match, with the values of `MatchType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    NotANumber = 0,
    No = 1,
    ShortNational = 2,
    National = 3,
    Exact = 4,
}

struct Core<'n> {
    country: i64,
    national: u64,
    extension: Option<&'n str>,
    zeros: Option<i64>,
}

impl<'n> Core<'n> {
    fn of(number: &'n Number) -> Self {
        Self {
            country: number.country,
            national: number.national,
            extension: number.extension.as_deref().filter(|text| !text.is_empty()),
            zeros: number.leading_zero.then(|| number.zeros.unwrap_or(1)),
        }
    }

    fn is_same_national(&self, other: &Self) -> bool {
        self.national == other.national
            && self.extension == other.extension
            && self.zeros == other.zeros
    }

    fn is_end_of_other(&self, other: &Self) -> bool {
        let (one, two) = (self.national.to_string(), other.national.to_string());
        one.ends_with(&two) || two.ends_with(&one)
    }
}

/// Compare two numbers.
pub fn numbers(one: &Number, two: &Number) -> Match {
    let (one, two) = (Core::of(one), Core::of(two));
    if one.extension.is_some() && two.extension.is_some() && one.extension != two.extension {
        return Match::No;
    }
    let both_known = one.country != 0 && two.country != 0;
    if both_known && one.country != two.country {
        return Match::No;
    }
    if one.is_same_national(&two) {
        return if both_known {
            Match::Exact
        } else {
            Match::National
        };
    }
    if one.is_end_of_other(&two) {
        return Match::ShortNational;
    }
    Match::No
}

/// The parsed number, or None if a country code is missing.
fn with_code(py: Python<'_>, state: &State, text: &[char]) -> Step<Option<Number>> {
    match parse(py, state, text, Some(UNKNOWN_REGION), true) {
        Ok(number) => Ok(Some(number)),
        Err(Stop::Refuse(Refusal::InvalidCountryCode, _)) => Ok(None),
        Err(stop) => Err(stop),
    }
}

fn or_not_a_number(result: Step<Match>) -> Step<Match> {
    match result {
        Err(Stop::Refuse(..)) => Ok(Match::NotANumber),
        result => result,
    }
}

/// Compare a number with a text.
pub fn number_and_text(py: Python<'_>, state: &State, one: &Number, text: &[char]) -> Step<Match> {
    let compare = || {
        if let Some(two) = with_code(py, state, text)? {
            return Ok(numbers(one, &two));
        }
        let Some(country) = state.country(py, one.country)? else {
            return Ok(numbers(one, &parse(py, state, text, None, false)?));
        };
        let two = parse(py, state, text, Some(country.main()?), true)?;
        Ok(match numbers(one, &two) {
            Match::Exact => Match::National,
            other => other,
        })
    };
    or_not_a_number(compare())
}

/// Compare two texts.
pub fn texts(py: Python<'_>, state: &State, one: &[char], two: &[char]) -> Step<Match> {
    let compare = || {
        if let Some(number) = with_code(py, state, one)? {
            return number_and_text(py, state, &number, two);
        }
        if let Some(number) = with_code(py, state, two)? {
            return number_and_text(py, state, &number, one);
        }
        let one = parse(py, state, one, None, false)?;
        let two = parse(py, state, two, None, false)?;
        Ok(numbers(&one, &two))
    };
    or_not_a_number(compare())
}
