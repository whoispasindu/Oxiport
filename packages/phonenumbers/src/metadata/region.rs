//! The metadata of one region.

use pyo3::prelude::*;
use pyo3::types::PyTuple;

use super::formats::Formats;
use crate::regex::{Regex, Template};
use crate::stop::{Step, Stop};

/// The types of numbers, with the values of `PhoneNumberType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    FixedLine = 0,
    Mobile = 1,
    FixedLineOrMobile = 2,
    TollFree = 3,
    PremiumRate = 4,
    SharedCost = 5,
    Voip = 6,
    PersonalNumber = 7,
    Pager = 8,
    Uan = 9,
    Voicemail = 10,
    Unknown = 99,
}

/// What numbers of one type look like.
#[derive(Debug)]
pub struct Desc {
    pattern: Option<Regex>,
    /// The possible lengths, in the order of the metadata.
    pub lengths: Vec<i64>,
    /// The lengths that are only possible inside the region.
    pub local_lengths: Vec<i64>,
}

impl Desc {
    /// Whether a number of this length can match.
    pub fn allows_length(&self, length: usize) -> bool {
        self.lengths.is_empty() || self.lengths.contains(&(length as i64))
    }

    /// Whether the whole number, or its start if that is enough, matches the pattern.
    pub fn matches_pattern(&self, number: &[u8], start_is_enough: bool) -> Step<bool> {
        let Some(pattern) = &self.pattern else {
            return Ok(false);
        };
        let found = if start_is_enough {
            pattern.starts(number)?
        } else {
            pattern.whole(number)?
        };
        Ok(found.is_some())
    }

    /// Whether the number has a possible length and matches the pattern.
    pub fn matches(&self, number: &[u8]) -> Step<bool> {
        Ok(self.allows_length(number.len()) && self.matches_pattern(number, false)?)
    }

    /// Whether the metadata lists lengths for this type.
    pub fn has_lengths(&self) -> bool {
        self.lengths != [-1]
    }
}

/// The metadata of one region or of a country code that belongs to no region.
#[derive(Debug)]
pub struct Region {
    pub country: Option<i64>,
    pub general: Option<Desc>,
    pub fixed_line: Option<Desc>,
    pub mobile: Option<Desc>,
    pub toll_free: Option<Desc>,
    pub premium_rate: Option<Desc>,
    pub shared_cost: Option<Desc>,
    pub voip: Option<Desc>,
    pub personal_number: Option<Desc>,
    pub pager: Option<Desc>,
    pub uan: Option<Desc>,
    pub voicemail: Option<Desc>,
    pub emergency: Option<Desc>,
    pub short_code: Option<Desc>,
    pub standard_rate: Option<Desc>,
    pub carrier_specific: Option<Desc>,
    pub sms_services: Option<Desc>,
    pub no_international_dialling: Option<Desc>,
    pub same_mobile_and_fixed_line: bool,
    pub mobile_number_portable: bool,
    pub leading_digits: Option<Regex>,
    pub international_prefix: Option<Regex>,
    /// The prefix to dial for other countries, if there is only one.
    pub dialling_prefix: Option<String>,
    pub national_prefix: Option<String>,
    pub prefix_for_parsing: Option<Regex>,
    pub prefix_transform: Option<Template>,
    pub extension_prefix: Option<String>,
    pub formats: Formats,
    pub international_formats: Formats,
}

/// Read a text attribute; an empty text counts as None where the original treats both alike.
pub(super) fn text(object: &Bound<'_, PyAny>, name: &str) -> Step<Option<String>> {
    object.getattr(name)?.extract().map_err(|_| Stop::Decline)
}

pub(super) fn regex(pattern: &str) -> Step<Regex> {
    Regex::new(pattern).ok_or(Stop::Decline)
}

fn optional_regex(object: &Bound<'_, PyAny>, name: &str) -> Step<Option<Regex>> {
    let pattern = text(object, name)?;
    pattern.as_deref().map(regex).transpose()
}

fn desc(metadata: &Bound<'_, PyAny>, name: &str) -> Step<Option<Desc>> {
    let object = metadata.getattr(name)?;
    if object.is_none() {
        return Ok(None);
    }
    let lengths = |name| {
        let lengths = object.getattr(name)?;
        let lengths = lengths.cast_exact::<PyTuple>().map_err(|_| Stop::Decline)?;
        lengths.extract().map_err(|_| Stop::Decline)
    };
    let pattern = text(&object, "national_number_pattern")?.filter(|pattern| !pattern.is_empty());
    Ok(Some(Desc {
        pattern: pattern.as_deref().map(regex).transpose()?,
        lengths: lengths("possible_length")?,
        local_lengths: lengths("possible_length_local_only")?,
    }))
}

/// Whether the prefix is the same for all numbers, such as `00` or `8~10`.
fn is_single_prefix(prefix: &str) -> bool {
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let mut parts = prefix.splitn(2, ['~', '\u{2053}', '\u{223c}', '\u{ff5e}']);
    parts.all(is_number)
}

impl Region {
    /// Convert a `PhoneMetadata` object.
    pub(super) fn read(object: &Bound<'_, PyAny>) -> Step<Self> {
        let flag = |name: &str| -> Step<bool> { Ok(object.getattr(name)?.is_truthy()?) };
        let prefix_for_parsing = text(object, "national_prefix_for_parsing")?
            .filter(|pattern| !pattern.is_empty())
            .map(|pattern| regex(&pattern))
            .transpose()?;
        let groups = prefix_for_parsing.as_ref().map_or(0, |regex| regex.groups);
        let prefix_transform = text(object, "national_prefix_transform_rule")?
            .filter(|rule| !rule.is_empty())
            .map(|rule| Template::new(&rule, groups).ok_or(Stop::Decline))
            .transpose()?;
        if prefix_transform.is_some() && groups == 0 {
            return Err(Stop::Decline);
        }
        let single_prefix =
            text(object, "international_prefix")?.filter(|prefix| is_single_prefix(prefix));
        Ok(Self {
            country: object
                .getattr("country_code")?
                .extract()
                .map_err(|_| Stop::Decline)?,
            general: desc(object, "general_desc")?,
            fixed_line: desc(object, "fixed_line")?,
            mobile: desc(object, "mobile")?,
            toll_free: desc(object, "toll_free")?,
            premium_rate: desc(object, "premium_rate")?,
            shared_cost: desc(object, "shared_cost")?,
            voip: desc(object, "voip")?,
            personal_number: desc(object, "personal_number")?,
            pager: desc(object, "pager")?,
            uan: desc(object, "uan")?,
            voicemail: desc(object, "voicemail")?,
            emergency: desc(object, "emergency")?,
            short_code: desc(object, "short_code")?,
            standard_rate: desc(object, "standard_rate")?,
            carrier_specific: desc(object, "carrier_specific")?,
            sms_services: desc(object, "sms_services")?,
            no_international_dialling: desc(object, "no_international_dialling")?,
            same_mobile_and_fixed_line: flag("same_mobile_and_fixed_line_pattern")?,
            mobile_number_portable: flag("mobile_number_portable_region")?,
            leading_digits: optional_regex(object, "leading_digits")?,
            international_prefix: optional_regex(object, "international_prefix")?,
            dialling_prefix: text(object, "preferred_international_prefix")?.or(single_prefix),
            national_prefix: text(object, "national_prefix")?,
            prefix_for_parsing,
            prefix_transform,
            extension_prefix: text(object, "preferred_extn_prefix")?,
            formats: Formats::read(&object.getattr("number_format")?)?,
            international_formats: Formats::read(&object.getattr("intl_number_format")?)?,
        })
    }

    /// The description of a type of number.
    pub fn desc(&self, kind: Kind) -> Option<&Desc> {
        match kind {
            Kind::PremiumRate => &self.premium_rate,
            Kind::TollFree => &self.toll_free,
            Kind::Mobile => &self.mobile,
            Kind::FixedLine | Kind::FixedLineOrMobile => &self.fixed_line,
            Kind::SharedCost => &self.shared_cost,
            Kind::Voip => &self.voip,
            Kind::PersonalNumber => &self.personal_number,
            Kind::Pager => &self.pager,
            Kind::Uan => &self.uan,
            Kind::Voicemail => &self.voicemail,
            Kind::Unknown => &self.general,
        }
        .as_ref()
    }

    /// The general description, which every region has.
    pub fn general(&self) -> Step<&Desc> {
        self.general.as_ref().ok_or(Stop::Decline)
    }
}
