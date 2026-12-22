//! Prefixes for other countries, country codes and national prefixes.

use pyo3::prelude::*;

use super::normalize::{digits_only, normalize};
use crate::chars::is_plus;
use crate::check::{Length, test_length};
use crate::metadata::{Kind, Region, State};
use crate::number::{Number, Source};
use crate::regex::Regex;
use crate::stop::{NOTHING_AFTER_PLUS, Refusal, Step, Stop};

const MAX_COUNTRY_CODE_LENGTH: usize = 3;

/// The country code at the start of the digits and its length, like `_extract_country_code`.
pub fn country_code(py: Python<'_>, state: &State, digits: &[u8]) -> Step<Option<(i64, usize)>> {
    if digits.first() == Some(&b'0') {
        return Ok(None);
    }
    let mut code = 0;
    for (position, digit) in digits.iter().take(MAX_COUNTRY_CODE_LENGTH).enumerate() {
        code = code * 10 + i64::from(digit - b'0');
        if state.country(py, code)?.is_some() {
            return Ok(Some((code, position + 1)));
        }
    }
    Ok(None)
}

/// Take the country code off a number and store it, trying again without a plus sign if that fails.
pub fn strip_country_code(
    py: Python<'_>,
    state: &State,
    text: &[char],
    metadata: Option<&Region>,
    number: &mut Number,
) -> Step<Vec<u8>> {
    match strip_once(py, state, text, metadata, number) {
        Err(Stop::Refuse(Refusal::InvalidCountryCode, _))
            if text.first().copied().is_some_and(is_plus) =>
        {
            let pluses = text.iter().take_while(|&&c| is_plus(c)).count();
            let rest = text.get(pluses..).unwrap_or_default();
            let digits = strip_once(py, state, rest, metadata, number)?;
            if number.country == 0 {
                return Err(Stop::Refuse(
                    Refusal::InvalidCountryCode,
                    NOTHING_AFTER_PLUS,
                ));
            }
            Ok(digits)
        }
        result => result,
    }
}

/// Like `_maybe_extract_country_code`: the country stays 0 if there is no country code.
fn strip_once(
    py: Python<'_>,
    state: &State,
    text: &[char],
    metadata: Option<&Region>,
    number: &mut Number,
) -> Step<Vec<u8>> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let idd = metadata.and_then(|metadata| metadata.international_prefix.as_ref());
    let (source, digits) = strip_international_prefix(text, idd)?;
    number.source = source;
    if source != Source::DefaultCountry {
        if digits.len() <= super::MIN_LENGTH {
            return Err(Stop::Refuse(
                Refusal::TooShortAfterIdd,
                "Phone number had an IDD, but after this was not long enough to be a viable phone number.",
            ));
        }
        let (code, length) = country_code(py, state, &digits)?.ok_or(Stop::Refuse(
            Refusal::InvalidCountryCode,
            "Country calling code supplied was not recognised.",
        ))?;
        number.country = code;
        return Ok(digits.get(length..).unwrap_or_default().to_vec());
    }
    if let Some(metadata) = metadata
        && let Some(rest) = without_default_code(&digits, metadata)?
    {
        number.source = Source::WithoutPlusSign;
        number.country = metadata.country.ok_or(Stop::Decline)?;
        return Ok(rest);
    }
    Ok(Vec::new())
}

/// The number without the region's own country code, if the number only makes sense that way.
fn without_default_code(digits: &[u8], metadata: &Region) -> Step<Option<Vec<u8>>> {
    let code = metadata.country.ok_or(Stop::Decline)?.to_string();
    let Some(rest) = digits.strip_prefix(code.as_bytes()) else {
        return Ok(None);
    };
    let general = metadata.general()?;
    let rest = strip_national_prefix(rest, metadata)?.number;
    let only_without =
        !general.matches_pattern(digits, false)? && general.matches_pattern(&rest, false)?;
    let is_code =
        only_without || test_length(digits.len(), metadata, Kind::Unknown)? == Length::TooLong;
    Ok(is_code.then_some(rest))
}

fn strip_international_prefix(text: &[char], idd: Option<&Regex>) -> Step<(Source, Vec<u8>)> {
    let pluses = text.iter().take_while(|&&c| is_plus(c)).count();
    if pluses > 0 {
        let rest = text.get(pluses..).unwrap_or_default();
        return Ok((Source::PlusSign, normalize(rest)));
    }
    let digits = normalize(text);
    if let Some(idd) = idd
        && let Some(found) = idd.starts(&digits)?
    {
        let rest = digits.get(found.end()..).unwrap_or_default();
        if rest.first() != Some(&b'0') {
            return Ok((Source::Idd, rest.to_vec()));
        }
    }
    Ok((Source::DefaultCountry, digits))
}

/// A number without its national prefix.
#[derive(Debug)]
pub struct Stripped {
    pub number: Vec<u8>,
    pub carrier: Option<String>,
    pub changed: bool,
}

/// Take the national prefix and the carrier code off, like `_maybe_strip_national_prefix_carrier_code`.
pub fn strip_national_prefix(digits: &[u8], metadata: &Region) -> Step<Stripped> {
    let unchanged = Stripped {
        number: digits.to_vec(),
        carrier: None,
        changed: false,
    };
    let Some(prefix) = metadata
        .prefix_for_parsing
        .as_ref()
        .filter(|_| !digits.is_empty())
    else {
        return Ok(unchanged);
    };
    let Some(found) = prefix.starts(digits)? else {
        return Ok(unchanged);
    };
    let general = metadata.general()?;
    let rest = digits.get(found.end()..).unwrap_or_default();
    let transform = metadata
        .prefix_transform
        .as_ref()
        .filter(|_| found.get(prefix.groups).is_some());
    let (number, has_carrier) = match transform {
        None => (rest.to_vec(), prefix.groups > 0),
        Some(transform) => {
            let mut output = String::new();
            transform.expand(&found, digits, &mut output);
            let mut output = output.into_bytes();
            output.extend_from_slice(rest);
            (output, prefix.groups > 1)
        }
    };
    if general.matches_pattern(digits, false)? && !general.matches_pattern(&number, false)? {
        return Ok(unchanged);
    }
    let carrier = found
        .text(1, digits)
        .filter(|_| has_carrier)
        .and_then(|carrier| std::str::from_utf8(carrier).ok())
        .map(str::to_owned);
    Ok(Stripped {
        number,
        carrier,
        changed: true,
    })
}

/// Whether the digits of a text start with the national prefix.
pub fn has_national_prefix(text: &[char], metadata: &Region) -> Step<bool> {
    Ok(strip_national_prefix(&digits_only(text), metadata)?.changed)
}
