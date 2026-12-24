//! Identifiers, numbers and punctuation, each of which gives where it ends.

use crate::chars::is_digit;
use crate::scanner::Scanner;
use crate::tables::{IDENTIFIER_PART, IDENTIFIER_START};
use crate::words::PUNCTUATION;

fn is_in(table: &[(char, char)], letter: char) -> bool {
    let after = table.partition_point(|&(first, _)| first <= letter);
    after
        .checked_sub(1)
        .and_then(|index| table.get(index))
        .is_some_and(|&(_, last)| letter <= last)
}

fn skip(input: &Scanner, from: usize, test: impl Fn(char) -> bool) -> usize {
    input.find(from, |_, letter| !test(letter))
}

/// `\\u[0-9a-fA-F]{4}|\\u\{[0-9a-fA-F]+\}`.
fn escape_end(input: &Scanner, at: usize) -> Option<usize> {
    if !input.starts_at(at, "\\u") {
        return None;
    }
    let hex = |index| {
        input
            .get(index)
            .is_some_and(|c: char| c.is_ascii_hexdigit())
    };
    if (at + 2..at + 6).all(hex) {
        return Some(at + 6);
    }
    if input.get(at + 2) != Some('{') {
        return None;
    }
    let end = skip(input, at + 3, |letter| letter.is_ascii_hexdigit());
    (end > at + 3 && input.get(end) == Some('}')).then_some(end + 1)
}

fn letter_end(input: &Scanner, at: usize, table: &[(char, char)]) -> Option<usize> {
    escape_end(input, at).or_else(|| {
        let found = input.get(at).is_some_and(|letter| is_in(table, letter));
        found.then_some(at + 1)
    })
}

/// Where the longest run of identifier characters ends.
pub fn identifier_part_end(input: &Scanner, mut at: usize) -> usize {
    while let Some(next) = letter_end(input, at, IDENTIFIER_PART) {
        at = next;
    }
    at
}

/// `acorn.identifier`.
pub fn identifier_end(input: &Scanner, at: usize) -> Option<usize> {
    let second = letter_end(input, at, IDENTIFIER_START)?;
    Some(identifier_part_end(input, second))
}

fn is_digit_or_underscore(letter: char) -> bool {
    letter == '_' || is_digit(letter)
}

/// `0x`, `0o` and `0b` numbers.
fn radix_end(input: &Scanner, at: usize) -> Option<usize> {
    if input.get(at) != Some('0') {
        return None;
    }
    let test: fn(char) -> bool = match input.get(at + 1)? {
        'x' | 'X' => |c| c.is_ascii_hexdigit() || c == '_',
        'o' | 'O' => |c| matches!(c, '0'..='7' | '_'),
        'b' | 'B' => |c| matches!(c, '0' | '1' | '_'),
        _ => return None,
    };
    let end = skip(input, at + 2, test);
    Some(end + usize::from(input.get(end) == Some('n')))
}

fn exponent_end(input: &Scanner, at: usize) -> usize {
    if !matches!(input.get(at), Some('e' | 'E')) {
        return at;
    }
    let digits = at + 1 + usize::from(matches!(input.get(at + 1), Some('+' | '-')));
    let end = skip(input, digits, is_digit_or_underscore);
    if end > digits { end } else { at }
}

/// `number_pattern`.
pub fn number_end(input: &Scanner, at: usize) -> Option<usize> {
    if let Some(end) = radix_end(input, at) {
        return Some(end);
    }
    let first = input.get(at)?;
    let end = if first == '.' && input.get(at + 1).is_some_and(is_digit) {
        skip(input, at + 2, is_digit_or_underscore)
    } else if is_digit(first) {
        let whole = skip(input, at + 1, is_digit_or_underscore);
        match input.get(whole) {
            Some('n') => return Some(whole + 1),
            Some('.') => skip(input, whole + 1, is_digit_or_underscore),
            _ => whole,
        }
    } else {
        return None;
    };
    Some(exponent_end(input, end))
}

/// `punct_pattern`.
pub fn punct_end(input: &Scanner, at: usize) -> Option<usize> {
    if input.starts_at(at, "?.") && !input.get(at + 2).is_some_and(is_digit) {
        return Some(at + 2);
    }
    let first = input.get(at)?;
    PUNCTUATION
        .iter()
        .find(|text| text.starts_with(first) && input.starts_at(at, text))
        .map(|text| at + text.len())
}
