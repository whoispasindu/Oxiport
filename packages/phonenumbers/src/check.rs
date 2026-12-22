//! Whether numbers are possible or valid, and of what type.

use pyo3::prelude::*;

use crate::metadata::{Kind, Region, State};
use crate::number::Number;
use crate::stop::{Step, Stop};

/// How the length of a number fits, with the values of `ValidationResult`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Possible = 0,
    InvalidCountryCode = 1,
    TooShort = 2,
    TooLong = 3,
    PossibleLocalOnly = 4,
    Invalid = 5,
}

impl Length {
    /// Whether a number of this length can exist.
    pub fn is_possible(self) -> bool {
        matches!(self, Self::Possible | Self::PossibleLocalOnly)
    }
}

/// Compare a length with those of a type of number, like `_test_number_length`.
pub fn test_length(length: usize, metadata: &Region, kind: Kind) -> Step<Length> {
    let general = metadata.general()?;
    let Some(desc) = metadata.desc(kind) else {
        if kind == Kind::FixedLineOrMobile {
            return test_length(length, metadata, Kind::Mobile);
        }
        return Ok(Length::Invalid);
    };
    if kind == Kind::FixedLineOrMobile && !desc.has_lengths() {
        return test_length(length, metadata, Kind::Mobile);
    }
    let or_general = |lengths: &'_ Vec<i64>| {
        if lengths.is_empty() {
            general.lengths.clone()
        } else {
            lengths.clone()
        }
    };
    if kind == Kind::FixedLineOrMobile
        && let Some(mobile) = metadata
            .mobile
            .as_ref()
            .filter(|mobile| mobile.has_lengths())
    {
        let mut lengths = or_general(&desc.lengths);
        lengths.extend(or_general(&mobile.lengths));
        lengths.sort_unstable();
        let mut local = desc.local_lengths.clone();
        local.extend(&mobile.local_lengths);
        return compare(length, &lengths, &local);
    }
    let lengths = if desc.lengths.is_empty() {
        &general.lengths
    } else {
        &desc.lengths
    };
    compare(length, lengths, &desc.local_lengths)
}

fn compare(length: usize, lengths: &[i64], local: &[i64]) -> Step<Length> {
    let length = length as i64;
    if local.contains(&length) {
        return Ok(Length::PossibleLocalOnly);
    }
    let (Some(&shortest), Some(&longest)) = (lengths.first(), lengths.last()) else {
        return Err(Stop::Decline);
    };
    Ok(if shortest == length {
        Length::Possible
    } else if shortest > length {
        Length::TooShort
    } else if longest < length {
        Length::TooLong
    } else if lengths.contains(&length) {
        Length::Possible
    } else {
        Length::Invalid
    })
}

/// Whether a number of a type is possible, going by its length.
pub fn possible_length(py: Python<'_>, state: &State, number: &Number, kind: Kind) -> Step<Length> {
    if state.country(py, number.country)?.is_none() {
        return Ok(Length::InvalidCountryCode);
    }
    let metadata = state
        .main_region(py, number.country)?
        .ok_or(Stop::Decline)?;
    test_length(number.national_significant().len(), metadata, kind)
}

/// The type of a national number in a region, like `_number_type_helper`.
pub fn kind_in(number: &[u8], metadata: &Region) -> Step<Kind> {
    let is = |kind| match metadata.desc(kind) {
        Some(desc) => desc.matches(number),
        None => Ok(false),
    };
    if !is(Kind::Unknown)? {
        return Ok(Kind::Unknown);
    }
    for kind in [
        Kind::PremiumRate,
        Kind::TollFree,
        Kind::SharedCost,
        Kind::Voip,
        Kind::PersonalNumber,
        Kind::Pager,
        Kind::Uan,
        Kind::Voicemail,
    ] {
        if is(kind)? {
            return Ok(kind);
        }
    }
    let same = metadata.same_mobile_and_fixed_line;
    if is(Kind::FixedLine)? {
        let both = same || is(Kind::Mobile)?;
        return Ok(if both {
            Kind::FixedLineOrMobile
        } else {
            Kind::FixedLine
        });
    }
    let mobile = !same && is(Kind::Mobile)?;
    Ok(if mobile { Kind::Mobile } else { Kind::Unknown })
}

/// The region of a number, with its type where that had to be found out on the way.
fn locate<'s>(
    py: Python<'_>,
    state: &'s State,
    number: &Number,
) -> Step<Option<(&'s str, Option<Kind>)>> {
    let Some(country) = state.country(py, number.country)? else {
        return Ok(None);
    };
    if let [only] = country.regions.as_slice() {
        return Ok(Some((only, None)));
    }
    let digits = number.national_significant();
    for name in &country.regions {
        let Some(metadata) = state.region(py, name)? else {
            continue;
        };
        if let Some(leading) = &metadata.leading_digits {
            if leading.starts(&digits)?.is_some() {
                return Ok(Some((name, None)));
            }
            continue;
        }
        let kind = kind_in(&digits, metadata)?;
        if kind != Kind::Unknown {
            return Ok(Some((name, Some(kind))));
        }
    }
    Ok(None)
}

/// The region of a number, like `region_code_for_number`.
pub fn region_of<'s>(py: Python<'_>, state: &'s State, number: &Number) -> Step<Option<&'s str>> {
    Ok(locate(py, state, number)?.map(|(name, _)| name))
}

/// The type of a number, like `number_type`.
pub fn kind_of(py: Python<'_>, state: &State, number: &Number) -> Step<Kind> {
    let Some((name, kind)) = locate(py, state, number)? else {
        return Ok(Kind::Unknown);
    };
    if let Some(kind) = kind {
        return Ok(kind);
    }
    match state.region_or_country(py, number.country, name)? {
        Some(metadata) => kind_in(&number.national_significant(), metadata),
        None => Ok(Kind::Unknown),
    }
}

/// Whether a number is valid in its own region, like `is_valid_number`.
pub fn is_valid(py: Python<'_>, state: &State, number: &Number) -> Step<bool> {
    match locate(py, state, number)? {
        None => Ok(false),
        Some((_, Some(_))) => Ok(true),
        Some((name, None)) => is_valid_in(py, state, number, name),
    }
}

/// Whether a number is valid in a region, like `is_valid_number_for_region`.
pub fn is_valid_in(py: Python<'_>, state: &State, number: &Number, name: &str) -> Step<bool> {
    let upper = name.to_uppercase();
    let Some(metadata) = state.region_or_country(py, number.country, &upper)? else {
        return Ok(false);
    };
    if name != "001" && metadata.country != Some(number.country) {
        return Ok(false);
    }
    Ok(kind_in(&number.national_significant(), metadata)? != Kind::Unknown)
}

/// Whether numbers of this type belong to a place, like `is_number_type_geographical`.
pub fn is_geographical(kind: Kind, country: i64) -> bool {
    matches!(kind, Kind::FixedLine | Kind::FixedLineOrMobile)
        || kind == Kind::Mobile && matches!(country, 52 | 54 | 55 | 62 | 86)
}

/// Whether a number can be dialled from other countries, like `can_be_internationally_dialled`.
pub fn is_reachable(py: Python<'_>, state: &State, number: &Number) -> Step<bool> {
    let metadata = match region_of(py, state, number)? {
        Some(name) => state.region(py, name)?,
        None => None,
    };
    match metadata.and_then(|metadata| metadata.no_international_dialling.as_ref()) {
        Some(desc) => Ok(!desc.matches(&number.national_significant())?),
        None => Ok(true),
    }
}
