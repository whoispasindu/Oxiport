//! Writing phone numbers.

use pyo3::prelude::*;

use crate::metadata::{Format, Region, State, apply};
use crate::number::Number;
use crate::stop::{Step, Stop};

/// The styles, with the values of `PhoneNumberFormat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    E164,
    International,
    National,
    Rfc3966,
}

impl Style {
    /// The style with this value.
    pub fn from_value(value: i64) -> Step<Self> {
        match value {
            0 => Ok(Self::E164),
            1 => Ok(Self::International),
            2 => Ok(Self::National),
            3 => Ok(Self::Rfc3966),
            _ => Err(Stop::Decline),
        }
    }
}

/// Write a number, like `format_number`. The national number 0 is declined, because its raw text matters.
pub fn format(py: Python<'_>, state: &State, number: &Number, style: Style) -> Step<String> {
    if number.national == 0 {
        return Err(Stop::Decline);
    }
    if style == Style::E164 {
        return Ok(number.e164());
    }
    let digits = number.national_significant();
    if state.country(py, number.country)?.is_none() {
        return Ok(digits.as_str().to_owned());
    }
    let metadata = state
        .main_region(py, number.country)?
        .ok_or(Stop::Decline)?;
    let mut output = format_national(py, &digits, metadata, style)?;
    push_extension(&mut output, number, metadata, style);
    Ok(with_country_code(number.country, style, &output))
}

/// Group the digits of a national number, like `_format_nsn`.
pub fn format_national(
    py: Python<'_>,
    digits: &[u8],
    metadata: &Region,
    style: Style,
) -> Step<String> {
    let formats = if metadata.international_formats.is_empty() || style == Style::National {
        &metadata.formats
    } else {
        &metadata.international_formats
    };
    match apply(py, formats, digits)? {
        Some(format) => group(format, digits, style),
        None => Ok(String::from_utf8_lossy(digits).into_owned()),
    }
}

fn group(format: &Format, digits: &[u8], style: Style) -> Step<String> {
    match style {
        Style::National => format.group_national(digits),
        Style::Rfc3966 => format.group_with_dashes(digits),
        Style::E164 | Style::International => format.group(digits),
    }
}

fn push_extension(output: &mut String, number: &Number, metadata: &Region, style: Style) {
    let Some(extension) = number.extension.as_ref().filter(|text| !text.is_empty()) else {
        return;
    };
    output.push_str(if style == Style::Rfc3966 {
        ";ext="
    } else {
        metadata.extension_prefix.as_deref().unwrap_or(" ext. ")
    });
    output.push_str(extension);
}

fn with_country_code(country: i64, style: Style, number: &str) -> String {
    match style {
        Style::E164 => format!("+{country}{number}"),
        Style::International => format!("+{country} {number}"),
        Style::Rfc3966 => format!("tel:+{country}-{number}"),
        Style::National => number.to_owned(),
    }
}

/// Write a number for dialling from another region, like `format_out_of_country_calling_number`.
pub fn format_from_abroad(
    py: Python<'_>,
    state: &State,
    number: &Number,
    from: &str,
) -> Step<String> {
    if !state.is_supported(py, from)? {
        return format(py, state, number, Style::International);
    }
    let digits = number.national_significant();
    let country = number.country;
    let Some(regions) = state.country(py, country)? else {
        return Ok(digits.as_str().to_owned());
    };
    let own = state
        .region(py, &from.to_uppercase())?
        .ok_or(Stop::Decline)?;
    if country == 1 {
        if regions.regions.iter().any(|name| name == from) {
            let national = format(py, state, number, Style::National)?;
            return Ok(format!("{country} {national}"));
        }
    } else if own.country == Some(country) {
        return format(py, state, number, Style::National);
    }
    if own.international_prefix.is_none() {
        return Err(Stop::Decline);
    }
    let metadata = state.main_region(py, country)?.ok_or(Stop::Decline)?;
    let mut output = format_national(py, &digits, metadata, Style::International)?;
    push_extension(&mut output, number, metadata, Style::International);
    Ok(match own.dialling_prefix.as_deref() {
        Some(prefix) if !prefix.is_empty() => format!("{prefix} {country} {output}"),
        _ => with_country_code(country, Style::International, &output),
    })
}
