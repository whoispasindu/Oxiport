//! Reading phone numbers from text.

mod extension;
mod extract;
mod normalize;
mod prefix;
mod viable;

use pyo3::prelude::*;

pub use extension::{MATCHING as EXTENSION_FOR_MATCHING, split as split_extension};
pub use extract::{before_second_number, possible_number, trim_unwanted_end};
pub use normalize::{
    convert_letters, diallable, digits_and_others, digits_only, has_letters, normalize,
};
pub use prefix::{has_national_prefix, strip_national_prefix};
pub use viable::{PUNCTUATION, is_viable};

use crate::chars::is_plus;
use crate::check::{Length, test_length};
use crate::metadata::{Kind, Region, State};
use crate::number::{Number, Source};
use crate::stop::{Refusal, Step, Stop};

const MAX_INPUT_LENGTH: usize = 250;
const MIN_LENGTH: usize = 2;
const MAX_LENGTH: usize = 17;

/// The region that stands for no region.
pub const UNKNOWN_REGION: &str = "ZZ";

const TOO_SHORT: Stop = Stop::Refuse(
    Refusal::TooShortNsn,
    "The string supplied is too short to be a phone number.",
);

/// Read a number, like `parse`.
pub fn parse(
    py: Python<'_>,
    state: &State,
    text: &[char],
    region: Option<&str>,
    check_region: bool,
) -> Step<Number> {
    if text.len() > MAX_INPUT_LENGTH {
        return Err(Stop::Refuse(
            Refusal::TooLong,
            "The string supplied was too long to parse.",
        ));
    }
    let national = extract::national_number(text)?;
    if !is_viable(&national)? {
        return Err(Stop::Refuse(
            Refusal::NotANumber,
            "The string supplied did not seem to be a phone number.",
        ));
    }
    let known_region = match region {
        Some(region) => state.is_supported(py, region)?,
        None => false,
    };
    if check_region && !known_region && !national.first().copied().is_some_and(is_plus) {
        return Err(Stop::Refuse(
            Refusal::InvalidCountryCode,
            "Missing or invalid default region.",
        ));
    }
    let (rest, extension) = split_extension(&national)?;
    let mut metadata = match region {
        Some(region) => state.region(py, &region.to_uppercase())?,
        None => None,
    };
    let mut number = Number {
        extension,
        ..Number::default()
    };
    let mut digits = prefix::strip_country_code(py, state, rest, metadata, &mut number)?;
    if number.country != 0 {
        let main = state
            .country(py, number.country)?
            .ok_or(Stop::Decline)?
            .main()?;
        if Some(main) != region {
            metadata = state.region_or_country(py, number.country, main)?;
            metadata.ok_or(Stop::Decline)?;
        }
    } else {
        digits = normalize(rest);
        if region.is_some() {
            let country = metadata.and_then(|metadata| metadata.country);
            number.country = country.ok_or(Stop::Decline)?;
        } else {
            number.source = Source::Unspecified;
        }
    }
    if digits.len() < MIN_LENGTH {
        return Err(TOO_SHORT);
    }
    if let Some(metadata) = metadata {
        digits = without_national_prefix(digits, metadata, &mut number)?;
    }
    finish(&digits, number)
}

fn without_national_prefix(
    digits: Vec<u8>,
    metadata: &Region,
    number: &mut Number,
) -> Step<Vec<u8>> {
    let stripped = strip_national_prefix(&digits, metadata)?;
    let length = test_length(stripped.number.len(), metadata, Kind::Unknown)?;
    if matches!(
        length,
        Length::TooShort | Length::PossibleLocalOnly | Length::Invalid
    ) {
        return Ok(digits);
    }
    number.carrier = stripped.carrier.filter(|carrier| !carrier.is_empty());
    Ok(stripped.number)
}

fn finish(digits: &[u8], mut number: Number) -> Step<Number> {
    if digits.len() < MIN_LENGTH {
        return Err(TOO_SHORT);
    }
    if digits.len() > MAX_LENGTH {
        return Err(Stop::Refuse(
            Refusal::TooLong,
            "The string supplied is too long to be a phone number.",
        ));
    }
    if !digits.iter().all(u8::is_ascii_digit) {
        return Err(Stop::Decline);
    }
    let zeros = digits.iter().take_while(|&&digit| digit == b'0').count();
    let zeros = zeros.min(digits.len() - 1);
    number.leading_zero = zeros > 0;
    number.zeros = (zeros > 1).then_some(zeros as i64);
    number.national = digits
        .iter()
        .fold(0, |value, digit| value * 10 + u64::from(digit - b'0'));
    Ok(number)
}
