//! How strict the search is.

use super::scan::Scan;
use crate::check::{is_valid, possible_length};
use crate::compare::{Match, number_and_text};
use crate::metadata::{Kind, apply};
use crate::number::{Number, Source};
use crate::parse::{digits_only, has_national_prefix};
use crate::stop::{Step, Stop};

/// The values of `Leniency`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Leniency {
    Possible,
    Valid,
    StrictGrouping,
    ExactGrouping,
}

impl Leniency {
    /// The leniency with this value.
    pub fn from_value(value: i64) -> Step<Self> {
        match value {
            0 => Ok(Self::Possible),
            1 => Ok(Self::Valid),
            2 => Ok(Self::StrictGrouping),
            3 => Ok(Self::ExactGrouping),
            _ => Err(Stop::Decline),
        }
    }
}

impl Scan<'_, '_> {
    /// Whether a parsed candidate counts as a number.
    pub fn accepts(&self, number: &Number, candidate: &[char]) -> Step<bool> {
        if self.leniency == Leniency::Possible {
            let length = possible_length(self.py, self.state, number, Kind::Unknown)?;
            return Ok(length.is_possible());
        }
        let grouping = self.leniency >= Leniency::StrictGrouping;
        if !is_valid(self.py, self.state, number)?
            || !self.has_only_valid_x(number, candidate)?
            || grouping && has_too_many_slashes(number, candidate)
            || !self.has_required_prefix(number, candidate)?
        {
            return Ok(false);
        }
        Ok(!grouping || self.is_grouped(number, candidate)?)
    }

    /// Whether every `x` stands for a carrier code or an extension, like `_contains_only_valid_x_chars`.
    fn has_only_valid_x(&self, number: &Number, candidate: &[char]) -> Step<bool> {
        let is_x = |position: usize| matches!(candidate.get(position), Some('x' | 'X'));
        let mut position = 0;
        while position + 1 < candidate.len() {
            if is_x(position) {
                if is_x(position + 1) {
                    position += 1;
                    let rest = candidate.get(position..).unwrap_or_default();
                    let found = number_and_text(self.py, self.state, number, rest)?;
                    if found != Match::National {
                        return Ok(false);
                    }
                } else {
                    let rest = digits_only(candidate.get(position..).unwrap_or_default());
                    if number.extension.as_deref().map(str::as_bytes) != Some(&rest) {
                        return Ok(false);
                    }
                }
            }
            position += 1;
        }
        Ok(true)
    }

    /// Whether the national prefix is there if it has to be, like `_is_national_prefix_present_if_required`.
    fn has_required_prefix(&self, number: &Number, candidate: &[char]) -> Step<bool> {
        if number.source != Source::DefaultCountry {
            return Ok(true);
        }
        let Some(country) = self.state.country(self.py, number.country)? else {
            return Ok(true);
        };
        let Some(metadata) = self.state.region(self.py, country.main()?)? else {
            return Ok(true);
        };
        let digits = number.national_significant();
        match apply(self.py, &metadata.formats, &digits)? {
            Some(format)
                if format.has_rule && !format.prefix_is_optional && !format.rule_is_first_group =>
            {
                has_national_prefix(candidate, metadata)
            }
            _ => Ok(true),
        }
    }
}

/// Whether there is more than one slash in the national number.
fn has_too_many_slashes(number: &Number, candidate: &[char]) -> bool {
    let mut parts = candidate.split(|&c| c == '/');
    let first = parts.next().unwrap_or_default();
    let more = parts.count();
    if more < 2 {
        return false;
    }
    let has_code = matches!(number.source, Source::PlusSign | Source::WithoutPlusSign);
    if has_code && digits_only(first) == number.country.to_string().as_bytes() {
        return more > 2;
    }
    true
}
