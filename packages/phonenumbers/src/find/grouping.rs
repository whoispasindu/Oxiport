//! Whether the digits of a candidate are grouped as people write them.

use super::scan::Scan;
use super::verify::Leniency;
use crate::format::{Style, format_national};
use crate::metadata::alternate_formats;
use crate::number::{Number, Source};
use crate::parse::digits_and_others;
use crate::stop::{Step, Stop};

impl Scan<'_, '_> {
    /// Whether the groups match a usual format, like `_check_number_grouping_is_valid`.
    pub fn is_grouped(&self, number: &Number, candidate: &[char]) -> Step<bool> {
        let written = digits_and_others(candidate);
        let digits = number.national_significant();
        let fits = |formatted: &str| {
            let groups: Vec<&str> = formatted.split('-').collect();
            if self.leniency == Leniency::ExactGrouping {
                Ok(is_grouped_exactly(number, &written, &groups))
            } else {
                self.is_grouped_loosely(number, &written, &groups)
            }
        };
        let metadata = self
            .state
            .main_region(self.py, number.country)?
            .ok_or(Stop::Decline)?;
        if fits(&format_national(
            self.py,
            &digits,
            metadata,
            Style::Rfc3966,
        )?)? {
            return Ok(true);
        }
        let alternates = alternate_formats(self.py, number.country)?;
        for format in alternates.iter().flat_map(|formats| formats.iter()) {
            if format.allows_start(&digits)? && fits(&format.group_with_dashes(&digits)?)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Like `_all_number_groups_remain_grouped`.
    fn is_grouped_loosely(&self, number: &Number, written: &str, groups: &[&str]) -> Step<bool> {
        let mut from = 0;
        if number.source != Source::DefaultCountry {
            let code = number.country.to_string();
            from = written.find(&code).map_or(0, |start| start + code.len());
        }
        for (position, group) in groups.iter().enumerate() {
            let rest = written.get(from..).unwrap_or_default();
            let Some(start) = rest.find(group) else {
                return Ok(false);
            };
            let after = rest.get(start + group.len()..).unwrap_or_default();
            if position == 0
                && after.starts_with(|c: char| c.is_ascii_digit())
                && self.has_national_prefix_in_metadata(number)?
            {
                let digits = number.national_significant();
                let rest = rest.get(start..).unwrap_or_default();
                return Ok(rest.starts_with(digits.as_str()));
            }
            from += start + group.len();
        }
        let extension = number.extension.as_deref().unwrap_or_default();
        Ok(written.get(from..).unwrap_or_default().contains(extension))
    }

    fn has_national_prefix_in_metadata(&self, number: &Number) -> Step<bool> {
        let country = self
            .state
            .country(self.py, number.country)?
            .ok_or(Stop::Decline)?;
        let metadata = self.state.region(self.py, country.main()?)?;
        Ok(metadata
            .and_then(|metadata| metadata.national_prefix.as_ref())
            .is_some_and(|prefix| !prefix.is_empty()))
    }
}

/// Like `_all_number_groups_are_exactly_present`.
fn is_grouped_exactly(number: &Number, written: &str, groups: &[&str]) -> bool {
    let mut parts = split_at_other_characters(written);
    while parts.len() > 1 && parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    let digits = number.national_significant();
    let last = parts
        .len()
        .checked_sub(if number.extension.is_some() { 2 } else { 1 });
    let own = last.map_or(parts.last(), |last| parts.get(last));
    if parts.len() == 1 || own.is_some_and(|part| part.contains(digits.as_str())) {
        return true;
    }
    let Some(last) = last else {
        return false;
    };
    let mut candidates = parts.iter().take(last + 1).rev();
    for group in groups.iter().skip(1).rev() {
        match candidates.next() {
            Some(part) if part == group => {}
            _ => return false,
        }
    }
    let first = groups.first().copied().unwrap_or_default();
    candidates.next().is_some_and(|part| part.ends_with(first))
}

fn split_at_other_characters(written: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = written;
    while let Some(end) = rest.find(|c: char| !c.is_ascii_digit()) {
        let (part, after) = rest.split_at(end);
        parts.push(part);
        rest = after.trim_start_matches(|c: char| !c.is_ascii_digit());
    }
    parts.push(rest);
    parts
}
