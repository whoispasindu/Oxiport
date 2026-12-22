//! The ways to group the digits of a number.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList};

use super::region::{regex, text};
use super::state::forget;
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
    leading: Seen,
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
        let patterns = object.getattr("leading_digits_pattern")?;
        let leading = Seen::read(&patterns)?;
        let patterns: Vec<String> = patterns.extract().map_err(|_| Stop::Decline)?;
        Ok(Self {
            international: template(&format)?,
            national: match &rule {
                Some(rule) => template(&with_rule(&format, rule)?)?,
                None => template(&format)?,
            },
            leading,
            leading_digits: patterns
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

/// A list of a program, with what was in it when it was converted.
#[derive(Debug)]
struct Seen {
    list: Py<PyList>,
    items: Vec<Py<PyAny>>,
}

impl Seen {
    fn read(list: &Bound<'_, PyAny>) -> Step<Self> {
        let list = list.cast_exact::<PyList>().map_err(|_| Stop::Decline)?;
        Ok(Self {
            list: list.clone().unbind(),
            items: list.iter().map(Bound::unbind).collect(),
        })
    }

    /// Decline if the list has other items now, and convert it again at the next call.
    fn check(&self, py: Python<'_>) -> Step<()> {
        let list = self.list.bind(py);
        if list.len() == self.items.len() && list.iter().zip(&self.items).all(|(a, b)| a.is(b)) {
            return Ok(());
        }
        forget();
        Err(Stop::Decline)
    }
}

/// A list of `NumberFormat` objects.
#[derive(Debug)]
pub struct Formats {
    seen: Seen,
    formats: Vec<Format>,
}

impl Formats {
    pub(super) fn read(list: &Bound<'_, PyAny>) -> Step<Self> {
        let seen = Seen::read(list)?;
        let formats = list.try_iter()?.map(|format| Format::read(&format?));
        Ok(Self {
            formats: formats.collect::<Step<_>>()?,
            seen,
        })
    }

    /// Whether there are no formats.
    pub fn is_empty(&self) -> bool {
        self.formats.is_empty()
    }

    /// The formats in their order.
    pub fn iter(&self) -> impl Iterator<Item = &Format> {
        self.formats.iter()
    }

    fn check(&self, py: Python<'_>) -> Step<()> {
        self.seen.check(py)?;
        self.iter().try_for_each(|format| format.leading.check(py))
    }
}

/// The first format for a number.
pub fn apply<'f>(py: Python<'_>, formats: &'f Formats, number: &[u8]) -> Step<Option<&'f Format>> {
    formats.seen.check(py)?;
    for format in formats.iter() {
        format.leading.check(py)?;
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
pub fn alternate_formats(py: Python<'_>, country: i64) -> Step<Option<Arc<Formats>>> {
    static KNOWN: Mutex<BTreeMap<i64, Arc<Formats>>> = Mutex::new(BTreeMap::new());
    static ALL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let matcher = "oxiport_phonenumbers.phonenumbermatcher";
    let all = ALL.import(py, matcher, "_ALT_NUMBER_FORMATS")?;
    let all = all.cast_exact::<PyDict>().map_err(|_| Stop::Decline)?;
    let Some(list) = all.get_item(country)? else {
        return Ok(None);
    };
    let known = KNOWN
        .try_lock()
        .map_err(|_| Stop::Decline)?
        .get(&country)
        .cloned();
    if let Some(known) = known
        && known.seen.list.is(&list)
        && known.check(py).is_ok()
    {
        return Ok(Some(known));
    }
    let formats = Arc::new(Formats::read(&list)?);
    let old = KNOWN
        .try_lock()
        .map_err(|_| Stop::Decline)?
        .insert(country, formats.clone());
    drop(old);
    Ok(Some(formats))
}
