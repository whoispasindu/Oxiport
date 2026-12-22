//! Finding the part of a text that holds the number.

use crate::chars::{info, is_plus};
use crate::stop::{Refusal, Step, Stop};

/// Cut off everything before the first digit or plus sign and after the number.
pub fn possible_number(text: &[char]) -> &[char] {
    let starts = |&c: &char| is_plus(c) || info(c).is_decimal();
    let start = text.iter().position(starts).unwrap_or(text.len());
    let number = trim_unwanted_end(text.get(start..).unwrap_or_default());
    before_second_number(number)
}

/// Cut off characters at the end that cannot belong to a number.
pub fn trim_unwanted_end(text: &[char]) -> &[char] {
    let belongs = |&c: &char| c == '#' || c != '_' && info(c).is_word();
    let end = text.iter().rposition(belongs).map_or(0, |last| last + 1);
    text.get(..end).unwrap_or_default()
}

/// Cut off a second number, as in `530-583-6985 x302/x2303`.
pub fn before_second_number(text: &[char]) -> &[char] {
    let starts = |position: &usize| {
        let rest = text.get(position + 1..).unwrap_or_default();
        rest.iter().find(|&&c| c != ' ') == Some(&'x')
    };
    let end = (0..text.len())
        .filter(|&position| matches!(text.get(position), Some('/' | '\\')))
        .find(starts)
        .unwrap_or(text.len());
    text.get(..end).unwrap_or_default()
}

fn find(text: &[char], wanted: &str) -> Option<usize> {
    let wanted: Vec<char> = wanted.chars().collect();
    text.windows(wanted.len()).position(|part| part == wanted)
}

const CONTEXT: &str = ";phone-context=";
const SCHEME: &str = "tel:";
const SUBADDRESS: &str = ";isub=";

/// The part of a text or a `tel:` address that holds the number.
pub fn national_number(text: &[char]) -> Step<Vec<char>> {
    if !text.contains(&';') {
        return Ok(possible_number(text).to_vec());
    }
    let mut number = match find(text, CONTEXT) {
        Some(position) => with_context(text, position)?,
        None => possible_number(text).to_vec(),
    };
    if let Some(end) = find(&number, SUBADDRESS).filter(|&end| end > 0) {
        number.truncate(end);
    }
    Ok(number)
}

fn with_context(text: &[char], position: usize) -> Step<Vec<char>> {
    let after = text.get(position + CONTEXT.len()..).unwrap_or_default();
    let context = after.split(|&c| c == ';').next().unwrap_or_default();
    if !is_global_number(context) && !is_domain(context) {
        return Err(Stop::Refuse(
            Refusal::NotANumber,
            "The phone-context value is invalid",
        ));
    }
    let start = find(text, SCHEME).map_or(0, |start| start + SCHEME.len());
    let own = text.get(start..position).unwrap_or_default();
    let mut number = Vec::new();
    if context.first() == Some(&'+') {
        number.extend_from_slice(context);
    }
    number.extend_from_slice(own);
    Ok(number)
}

fn is_global_number(context: &[char]) -> bool {
    let Some(('+', rest)) = context.split_first() else {
        return false;
    };
    let is_digit = |&c: &char| info(c).is_decimal();
    rest.iter().any(is_digit)
        && rest
            .iter()
            .all(|c| is_digit(c) || matches!(c, '-' | '.' | '(' | ')'))
}

fn is_domain(context: &[char]) -> bool {
    let inside = |&c: &char| c.is_ascii_alphabetic() || info(c).is_decimal();
    let is_label = |label: &[char]| {
        label.first().is_some_and(inside)
            && label.last().is_some_and(inside)
            && label.iter().all(|c| *c == '-' || inside(c))
    };
    let context = context.strip_suffix(&['.']).unwrap_or(context);
    let top = context.rsplit(|&c| c == '.').next().unwrap_or_default();
    top.first().is_some_and(char::is_ascii_alphabetic) && context.split(|&c| c == '.').all(is_label)
}
