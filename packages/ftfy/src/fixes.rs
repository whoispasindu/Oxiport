//! Fixes for single characters and short sequences. Each returns the new text.

use pyo3::prelude::*;

use crate::chars::{CHARACTERS, QUOTES, traits};
use crate::encodings::windows_1252;
use crate::pause::Pauses;
use crate::python::{html_entity, html_unescape, is_decimal};
use crate::stop::Outcome;
use crate::tables::{LIGATURES, WIDTHS};

const LONGEST_ENTITY: usize = 24;

/// Replaces every character that has a trait.
fn replace(text: &str, bit: u32, replacement: impl Fn(char, &mut String)) -> String {
    let characters = &*CHARACTERS;
    let mut fixed = String::with_capacity(text.len());
    for character in text.chars() {
        if characters.info(character).traits & bit == 0 {
            fixed.push(character);
        } else {
            replacement(character, &mut fixed);
        }
    }
    fixed
}

fn look_up(table: &[(char, &'static str)], character: char) -> &'static str {
    let found = table.binary_search_by_key(&character, |(key, _)| *key);
    found.map_or("", |index| table[index].1)
}

/// Takes C1 control characters for Windows-1252.
pub fn fix_c1_controls(text: &str) -> String {
    replace(text, traits::C1, |character, fixed| {
        fixed.push(windows_1252(character))
    })
}

/// Splits ligatures of Latin letters.
pub fn fix_latin_ligatures(text: &str) -> String {
    replace(text, traits::LIGATURE, |character, fixed| {
        fixed.push_str(look_up(LIGATURES, character));
    })
}

/// Gives characters their usual width.
pub fn fix_character_width(text: &str) -> String {
    replace(text, traits::WIDTH, |character, fixed| match character {
        '\u{ff01}'..='\u{ff5e}' => fixed.push(char::from((character as u32 - 0xfee0) as u8)),
        _ => fixed.push_str(look_up(WIDTHS, character)),
    })
}

/// Straightens curly quotes.
pub fn uncurl_quotes(text: &str) -> String {
    let [(single, _), (double, _)] = QUOTES;
    replace(text, traits::QUOTE, |character, fixed| {
        fixed.push(if character >= '\u{201c}' {
            double
        } else {
            single
        });
    })
}

/// Turns every kind of line break into `\n`.
pub fn fix_line_breaks(text: &str) -> String {
    replace(
        &text.replace("\r\n", "\n"),
        traits::LINE_BREAK,
        |_, fixed| fixed.push('\n'),
    )
}

/// Removes control characters that show nothing.
pub fn remove_control_chars(text: &str) -> String {
    replace(text, traits::CONTROL, |_, _| {})
}

/// Removes terminal escape sequences, such as those for colors.
pub fn remove_terminal_escapes(py: Python<'_>, text: &str) -> PyResult<String> {
    let mut fixed = String::with_capacity(text.len());
    let mut rest = text;
    let mut pauses = Pauses::default();
    while let Some(start) = rest.find("\x1b[") {
        let (before, sequence) = rest.split_at(start);
        pauses.after(py, start + 1)?;
        fixed.push_str(before);
        if let Some(length) = escape_length(py, sequence)? {
            rest = &sequence[length..];
        } else {
            fixed.push('\x1b');
            rest = &sequence[1..];
        }
    }
    fixed.push_str(rest);
    Ok(fixed)
}

/// Returns the length of the escape sequence at the start of a text: numbers, semicolons and a letter.
fn escape_length(py: Python<'_>, sequence: &str) -> PyResult<Option<usize>> {
    for (position, character) in sequence.char_indices().skip(2) {
        if character.is_ascii_alphabetic() {
            return Ok(Some(position + 1));
        }
        let is_parameter = character == ';' || character.is_ascii_digit();
        if !is_parameter && (character.is_ascii() || !is_decimal(py, character)?) {
            break;
        }
    }
    Ok(None)
}

/// Decodes HTML entities and character references.
pub fn unescape_html(py: Python<'_>, text: &str) -> Outcome<String> {
    let mut fixed = String::with_capacity(text.len());
    let mut rest = text;
    let mut pauses = Pauses::default();
    while let Some(start) = rest.find('&') {
        let (before, entity) = rest.split_at(start);
        pauses.after(py, start + 1)?;
        fixed.push_str(before);
        if let Some(length) = entity_length(entity) {
            let (entity, after) = entity.split_at(length);
            fixed.push_str(&decode_entity(py, entity)?);
            rest = after;
        } else {
            fixed.push('&');
            rest = &entity[1..];
        }
    }
    fixed.push_str(rest);
    Ok(fixed)
}

/// Returns the length of what looks like an entity at the start of a text.
fn entity_length(text: &str) -> Option<usize> {
    let prefix = if text.starts_with("&#") { 2 } else { 1 };
    let name = text.as_bytes().get(prefix..)?;
    let length = name
        .iter()
        .take_while(|byte| byte.is_ascii_alphanumeric())
        .count();
    let is_entity = (1..=LONGEST_ENTITY).contains(&length) && name.get(length) == Some(&b';');
    is_entity.then_some(prefix + length + 1)
}

fn decode_entity(py: Python<'_>, entity: &str) -> Outcome<String> {
    if let Some(value) = html_entity(py, entity)? {
        return Ok(value);
    }
    let Some(number) = entity.strip_prefix("&#") else {
        return Ok(entity.to_owned());
    };
    let decoded = match decode_number(number.trim_end_matches(';')) {
        Some(character) => character.to_string(),
        None => html_unescape(py, entity)?,
    };
    Ok(if decoded.contains(';') {
        entity.to_owned()
    } else {
        decoded
    })
}

/// Decodes the number of an ordinary character. Python knows what to do with the others.
fn decode_number(number: &str) -> Option<char> {
    let (digits, radix) = match number.strip_prefix(['x', 'X']) {
        Some(digits) => (digits, 16),
        None => (number, 10),
    };
    let character = char::from_u32(u32::from_str_radix(digits, radix).ok()?)?;
    matches!(character, ' '..='~' | '\u{a0}'..='\u{d7ff}').then_some(character)
}
