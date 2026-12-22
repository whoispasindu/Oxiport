//! Finds garbled text with the rules.

use pyo3::prelude::*;

use crate::chars::{CHARACTERS, Characters};
use crate::pause::Pauses;
use crate::python::is_word;
use crate::rules::{LONGEST, RULES};

/// ASCII characters that a rule can match before any other character.
const ASCII_BEFORE: usize = 2;

/// Searches a text for matches of the rules.
struct Search<'a, 'py> {
    py: Python<'py>,
    characters: &'static Characters,
    text: &'a str,
    pauses: Pauses,
}

impl Search<'_, '_> {
    /// Returns where the first match from a position on ends.
    fn next_end(&mut self, mut position: usize) -> PyResult<Option<usize>> {
        let bytes = self.text.as_bytes();
        let mut special = 0;
        while let Some(rest) = self.text.get(position..) {
            if special <= position {
                let Some(ahead) = bytes[position..].iter().position(|byte| !byte.is_ascii()) else {
                    return Ok(None);
                };
                special = position + ahead;
            }
            if special - position > ASCII_BEFORE {
                position = special - ASCII_BEFORE;
                continue;
            }
            if let Some(length) = self.match_length(rest, position == 0)? {
                return Ok(Some(position + length));
            }
            let length = rest.chars().next().map_or(1, char::len_utf8);
            self.pauses.after(self.py, length)?;
            position += length;
        }
        Ok(None)
    }

    /// Returns the length in bytes of what the first rule that fits matches at the start of `rest`.
    fn match_length(&self, rest: &str, is_start: bool) -> PyResult<Option<usize>> {
        let mut upcoming = rest.chars();
        let mut fitting = if is_start {
            u64::MAX
        } else {
            !self.characters.at_start
        };
        for position in 0..LONGEST {
            fitting &= match upcoming.next() {
                Some(character) => self.characters.info(character).rules[position],
                None => self.characters.finished[position],
            };
            if fitting & !self.characters.finished[position + 1] == 0 {
                break;
            }
        }
        while fitting != 0 {
            let first = fitting & fitting.wrapping_neg();
            let count = RULES[first.trailing_zeros() as usize].len();
            let is_match = first & self.characters.before_word == 0
                || match rest.chars().nth(count - 1) {
                    Some(last) => is_word(self.py, last)?,
                    None => false,
                };
            if is_match {
                return Ok(Some(rest.chars().take(count).map(char::len_utf8).sum()));
            }
            fitting &= !first;
        }
        Ok(None)
    }
}

/// Counts the unlikely combinations of characters in a text, up to a limit.
pub fn count(py: Python<'_>, text: &str, limit: usize) -> PyResult<usize> {
    let mut search = Search {
        py,
        characters: &CHARACTERS,
        text,
        pauses: Pauses::default(),
    };
    let (mut found, mut position) = (0, 0);
    while found < limit {
        let Some(end) = search.next_end(position)? else {
            break;
        };
        (found, position) = (found + 1, end);
    }
    Ok(found)
}

/// Whether a text looks garbled.
pub fn looks_garbled(py: Python<'_>, text: &str) -> PyResult<bool> {
    Ok(count(py, text, 1)? > 0)
}
