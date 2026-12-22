//! Going through a text, one candidate after the other.

use pyo3::prelude::*;

use super::patterns::{Patterns, patterns};
use super::verify::Leniency;
use crate::chars::{info, is_plus};
use crate::metadata::State;
use crate::number::Number;
use crate::parse::{before_second_number, parse, trim_unwanted_end};
use crate::regex::Groups;
use crate::stop::{Step, Stop};

const TRIES_BETWEEN_SIGNALS: i64 = 256;
const LONG_TEXT: usize = 4096;

/// A search through a text.
pub struct Scan<'t, 'py> {
    pub py: Python<'py>,
    pub state: &'t State,
    pub text: &'t [char],
    pub region: Option<&'t str>,
    pub leniency: Leniency,
    /// How many candidates may still fail.
    pub tries: i64,
}

/// A number in a text.
#[derive(Debug)]
pub struct Found<'t> {
    pub start: usize,
    pub text: &'t [char],
    pub number: Number,
}

impl<'t> Scan<'t, '_> {
    /// Find the next number from a position on, like `PhoneNumberMatcher._find`.
    pub fn next(&mut self, from: usize, min_length: i64) -> Step<Option<Found<'t>>> {
        let patterns = patterns()?;
        let mut from = from;
        let mut seen = 0;
        while self.tries > 0
            && let Some(found) = self.candidate(patterns, from)?
        {
            let candidate = self
                .text
                .get(found.start()..found.end())
                .unwrap_or_default();
            let candidate = before_second_number(candidate);
            if candidate.len() as i64 >= min_length {
                if let Some(found) = self.check(patterns, candidate, found.start())? {
                    return Ok(Some(found));
                }
                self.tries -= 1;
            }
            from = found.start() + candidate.len();
            seen += 1;
            if seen % TRIES_BETWEEN_SIGNALS == 0 {
                self.py.check_signals()?;
            }
        }
        Ok(None)
    }

    /// Find something that can be a number. Other threads can run during the search of a long text.
    fn candidate(&self, patterns: &Patterns, from: usize) -> Step<Option<Groups>> {
        let text = self.text;
        if text.len().saturating_sub(from) < LONG_TEXT {
            return patterns.candidate.search(text, from);
        }
        self.py.detach(|| patterns.candidate.search(text, from))
    }

    fn check(
        &mut self,
        patterns: &Patterns,
        candidate: &'t [char],
        start: usize,
    ) -> Step<Option<Found<'t>>> {
        if patterns.dates.search(candidate, 0)?.is_some() {
            return Ok(None);
        }
        if patterns.time_stamp.search(candidate, 0)?.is_some() {
            let after = self.text.get(start + candidate.len()..).unwrap_or_default();
            if patterns.minutes.starts(after)?.is_some() {
                return Ok(None);
            }
        }
        if let Some(found) = self.verified(patterns, candidate, start)? {
            return Ok(Some(found));
        }
        self.inside(patterns, candidate, start)
    }

    /// Look for a number inside a candidate that is none itself, like `_extract_inner_match`.
    fn inside(
        &mut self,
        patterns: &Patterns,
        candidate: &'t [char],
        start: usize,
    ) -> Step<Option<Found<'t>>> {
        for pattern in &patterns.inner {
            let mut next = pattern.search(candidate, 0)?;
            let mut is_first = true;
            while self.tries > 0
                && let Some(split) = &next
            {
                if is_first {
                    let before = candidate.get(..split.start()).unwrap_or_default();
                    let found = self.verified(patterns, trim_unwanted_end(before), start)?;
                    if found.is_some() {
                        return Ok(found);
                    }
                    self.tries -= 1;
                    is_first = false;
                }
                let (from, to) = split.get(1).ok_or(Stop::Decline)?;
                let part = trim_unwanted_end(candidate.get(from..to).unwrap_or_default());
                let found = self.verified(patterns, part, start + from)?;
                if found.is_some() {
                    return Ok(found);
                }
                self.tries -= 1;
                next = pattern.search(candidate, split.end())?;
            }
        }
        Ok(None)
    }

    /// Parse a candidate and check it, like `_parse_and_verify`.
    fn verified(
        &self,
        patterns: &Patterns,
        candidate: &'t [char],
        start: usize,
    ) -> Step<Option<Found<'t>>> {
        if !has_matching_brackets(candidate) || patterns.pages.search(candidate, 0)?.is_some() {
            return Ok(None);
        }
        if self.leniency >= Leniency::Valid && self.touches_a_word(candidate, start) {
            return Ok(None);
        }
        let number = match parse(self.py, self.state, candidate, self.region, true) {
            Ok(number) => number,
            Err(Stop::Refuse(..)) => return Ok(None),
            Err(stop) => return Err(stop),
        };
        Ok(self.accepts(&number, candidate)?.then_some(Found {
            start,
            text: candidate,
            number,
        }))
    }

    fn touches_a_word(&self, candidate: &[char], start: usize) -> bool {
        let is_part_of_word = |c: &char| *c == '%' || info(*c).is_currency() || is_latin(*c);
        let has_lead = candidate
            .first()
            .is_some_and(|&c| is_plus(c) || is_opening(c));
        let before = start
            .checked_sub(1)
            .and_then(|before| self.text.get(before));
        let after = self.text.get(start + candidate.len());
        !has_lead && before.is_some_and(is_part_of_word) || after.is_some_and(is_part_of_word)
    }
}

fn is_latin(c: char) -> bool {
    matches!(c, '\0'..='\u{24f}' | '\u{300}'..='\u{36f}' | '\u{1e00}'..='\u{1eff}')
        && info(c).is_letter_or_mark()
}

fn is_opening(c: char) -> bool {
    matches!(c, '(' | '[' | '\u{ff08}' | '\u{ff3b}')
}

fn is_closing(c: char) -> bool {
    matches!(c, ')' | ']' | '\u{ff09}' | '\u{ff3d}')
}

/// Whether there are at most a few pairs of brackets and none is left open.
fn has_matching_brackets(text: &[char]) -> bool {
    let is_bracket = |&c: &char| is_opening(c) || is_closing(c);
    let cut = |text: &'_ [char]| text.iter().position(is_bracket).unwrap_or(text.len());
    let mut rest = match text.split_first() {
        Some((&first, rest)) if is_opening(first) => rest,
        _ => text,
    };
    let mut length = cut(rest);
    if length > 0 && rest.get(length).copied().is_some_and(is_closing) {
        rest = rest.get(length + 1..).unwrap_or_default();
        length = cut(rest);
    }
    if length == 0 {
        return false;
    }
    rest = rest.get(length..).unwrap_or_default();
    for _ in 0..3 {
        let Some((&first, inner)) = rest.split_first() else {
            return true;
        };
        let length = cut(inner);
        let closed = inner.get(length).copied().is_some_and(is_closing);
        if !is_opening(first) || length == 0 || !closed {
            break;
        }
        rest = inner.get(length + 1..).unwrap_or_default();
    }
    cut(rest) == rest.len()
}
