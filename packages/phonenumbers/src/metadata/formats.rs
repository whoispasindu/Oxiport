//! The ways to group the digits of a number.

use std::sync::OnceLock;

use pyo3::prelude::*;

use super::region::{regex, text};
use crate::chars::is_punctuation;
use crate::regex::{Regex, Template, substitute};
use crate::stop::{Step, Stop};

/// One `NumberFormat`.
#[derive(Debug)]
pub struct Format {
    pattern: Regex,
    international: Template,
    national: Template,
    leading_digits: Vec<Regex>,
    /// Whether the rule for the national prefix does nothing but group the digits.
    pub rule_is_first_group: bool,
    /// Whether there is a rule for the national prefix.
    pub has_rule: bool,
    pub prefix_is_optional: bool,
}

impl Format {
    fn read(object: &Bound<'_, PyAny>) -> Step<Self> {
        let pattern = regex(&text(object, "pattern")?.ok_or(Stop::Decline)?)?;
        let format = text(object, "format")?.ok_or(Stop::Decline)?;
        let rule = text(object, "national_prefix_formatting_rule")?.filter(|rule| !rule.is_empty());
        let template = |text: &str| Template::new(text, pattern.groups).ok_or(Stop::Decline);
        let leading: Vec<String> = object
            .getattr("leading_digits_pattern")?
            .extract()
            .map_err(|_| Stop::Decline)?;
        Ok(Self {
            international: template(&format)?,
            national: match &rule {
                Some(rule) => template(&with_rule(&format, rule)?)?,
                None => template(&format)?,
            },
            leading_digits: leading
                .iter()
                .map(|text| regex(text))
                .collect::<Step<_>>()?,
            rule_is_first_group: rule
                .as_deref()
                .is_none_or(|rule| matches!(rule, "\\1" | "(\\1)" | "(\\1" | "\\1)")),
            has_rule: rule.is_some(),
            prefix_is_optional: object
                .getattr("national_prefix_optional_when_formatting")?
                .is_truthy()?,
            pattern,
        })
    }

    /// Whether the first pattern for the leading digits allows this number, if there is one.
    pub fn allows_start(&self, number: &[u8]) -> Step<bool> {
        match self.leading_digits.first() {
            Some(pattern) => Ok(pattern.starts(number)?.is_some()),
            None => Ok(true),
        }
    }

    /// Group the digits with separators.
    pub fn group(&self, number: &[u8]) -> Step<String> {
        substitute(&self.pattern, &self.international, number)
    }

    /// Group the digits as inside the country.
    pub fn group_national(&self, number: &[u8]) -> Step<String> {
        substitute(&self.pattern, &self.national, number)
    }

    /// Group the digits with a dash between the groups.
    pub fn group_with_dashes(&self, number: &[u8]) -> Step<String> {
        let grouped = self.group(number)?;
        let mut output = String::with_capacity(grouped.len());
        let mut after_separator = true;
        for c in grouped.chars() {
            if !is_punctuation(c) {
                output.push(c);
                after_separator = false;
            } else if !after_separator {
                output.push('-');
                after_separator = true;
            }
        }
        Ok(output)
    }
}

/// Put the rule for the national prefix in place of the first group of a format.
fn with_rule(format: &str, rule: &str) -> Step<String> {
    let start = format.find('\\').ok_or(Stop::Decline)?;
    let (before, group) = format.split_at(start);
    let (group, after) = group.split_at_checked(2).ok_or(Stop::Decline)?;
    let mut parts = rule.split("\\1");
    let mut output = format!("{before}{}", parts.next().unwrap_or_default());
    for part in parts {
        if part.contains('\\') || part.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(Stop::Decline);
        }
        output.push_str(group);
        output.push_str(part);
    }
    output.push_str(after);
    Ok(output)
}

/// Convert a list of `NumberFormat` objects.
pub(super) fn read_formats(list: &Bound<'_, PyAny>) -> Step<Vec<Format>> {
    list.try_iter()?
        .map(|format| Format::read(&format?))
        .collect()
}

/// The first format for a number.
pub fn apply<'f>(formats: &'f [Format], number: &[u8]) -> Step<Option<&'f Format>> {
    for format in formats {
        let starts = match format.leading_digits.last() {
            Some(pattern) => pattern.starts(number)?.is_some(),
            None => true,
        };
        if starts && format.pattern.whole(number)?.is_some() {
            return Ok(Some(format));
        }
    }
    Ok(None)
}

/// The other formats that people use for numbers of a country.
pub fn alternate_formats(py: Python<'_>, country: i64) -> Step<&'static [Format]> {
    static ALTERNATES: OnceLock<Vec<(i64, Vec<Format>)>> = OnceLock::new();
    let all = match ALTERNATES.get() {
        Some(all) => all,
        None => {
            let data = py
                .import("oxiport_phonenumbers.data")?
                .getattr("_ALT_NUMBER_FORMATS")?;
            let mut found = Vec::new();
            for pair in data.call_method0("items")?.try_iter()? {
                let (country, formats): (i64, Bound<'_, PyAny>) = pair?.extract()?;
                found.push((country, read_formats(&formats)?));
            }
            ALTERNATES.get_or_init(|| found)
        }
    };
    Ok(all
        .iter()
        .find(|(code, _)| *code == country)
        .map_or(&[], |(_, formats)| formats))
}
