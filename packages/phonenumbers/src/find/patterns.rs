//! The patterns that the original uses to find numbers in texts.

use std::sync::LazyLock;

use crate::parse::{EXTENSION_FOR_MATCHING, PUNCTUATION};
use crate::regex::Regex;
use crate::stop::{Step, Stop};

/// All patterns.
#[derive(Debug)]
pub struct Patterns {
    /// Something that can be a number.
    pub candidate: Regex,
    /// Page numbers in publications, such as `211-227 (2003)`.
    pub pages: Regex,
    /// Dates with slashes.
    pub dates: Regex,
    /// The start of a time stamp.
    pub time_stamp: Regex,
    /// The minutes that follow it.
    pub minutes: Regex,
    /// Ways to split a candidate that is no number itself.
    pub inner: Vec<Regex>,
}

const INNER: [&str; 6] = [
    r"/+(.*)",
    r"(\([^(]*)",
    r"(?:\s-|-\s)\s*(.+)",
    "[\u{2012}-\u{2015}\u{ff0d}]\\s*(.+)",
    r"\.+\s*([^.]+)",
    r"\s+(\S+)",
];

fn compile() -> Option<Patterns> {
    let candidate = format!(
        "(?:[(\\[\u{ff08}\u{ff3b}+\u{ff0b}][{PUNCTUATION}]{{0,4}}){{0,2}}\\d{{1,20}}\
         (?:[{PUNCTUATION}]{{0,4}}\\d{{1,20}}){{0,20}}(?:{EXTENSION_FOR_MATCHING})?"
    );
    Some(Patterns {
        candidate: Regex::ignoring_case(&candidate)?,
        pages: Regex::new(r"\d{1,5}-+\d{1,5}\s{0,4}\(\d{1,4}")?,
        dates: Regex::new(r"(?:(?:[0-3]?\d/[01]?\d)|(?:[01]?\d/[0-3]?\d))/(?:[12]\d)?\d{2}")?,
        time_stamp: Regex::new(r"[12]\d{3}[-/]?[01]\d[-/]?[0-3]\d +[0-2]\d$")?,
        minutes: Regex::new(r":[0-5]\d")?,
        inner: INNER
            .iter()
            .map(|pattern| Regex::new(pattern))
            .collect::<Option<_>>()?,
    })
}

/// The compiled patterns.
pub fn patterns() -> Step<&'static Patterns> {
    static PATTERNS: LazyLock<Option<Patterns>> = LazyLock::new(compile);
    PATTERNS.as_ref().ok_or(Stop::Decline)
}
