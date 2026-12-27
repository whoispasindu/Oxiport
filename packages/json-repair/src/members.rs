//! Whether a comma is followed by the next member of an object.

use std::iter::successors;

use crate::chars::{is_alnum, is_alpha, is_digit, is_space};
use crate::cursor::Parser;
use crate::strict::{Fault, read_first};

const LONGEST: isize = 4096;

fn is_newline(letter: char) -> bool {
    matches!(letter, '\n' | '\r')
}

fn is_word(letter: char) -> bool {
    is_alnum(letter) || matches!(letter, '_' | '-')
}

impl Parser {
    /// Whether a complete key and a colon follow the comma at this offset, after a key without a value.
    pub fn has_member_after(&self, comma: isize) -> bool {
        let start = self.scroll(comma + 1);
        match self.at(start) {
            Some('"') => self.is_quoted_key(start + 1),
            Some(letter) if is_alpha(letter) || letter == '_' => self.is_clear_bare_member(start),
            _ => false,
        }
    }

    fn is_quoted_key(&self, start: isize) -> bool {
        let begin = self.index + start;
        let length = self
            .slice(begin, begin + LONGEST)
            .iter()
            .position(|letter| matches!(letter, '"' | '\\') || is_newline(*letter))
            .map_or(LONGEST, usize::cast_signed);
        self.work(length);
        self.at(start + length) == Some('"')
            && self.at(self.scroll(start + length + 1)) == Some(':')
    }

    fn is_clear_bare_member(&self, start: isize) -> bool {
        let colon = self.scroll(self.skip_while(start, is_word));
        if self.at(colon) != Some(':') || !self.at(colon + 1).is_some_and(is_space) {
            return false;
        }
        self.at(self.scroll(colon + 1)).is_some_and(|letter| {
            matches!(letter, '"' | '\'' | '{' | '[' | '-') || is_digit(letter)
        })
    }

    /// Whether members on their own lines follow this comma, up to one whose value is valid JSON.
    pub fn starts_member_lines(&mut self, key: isize, value: isize) -> bool {
        let mut commas = Vec::new();
        let is_member = self.follow_lines(&mut commas, key, value);
        self.member_lines
            .extend(commas.into_iter().map(|comma| (comma, is_member)));
        is_member
    }

    fn follow_lines(&self, commas: &mut Vec<isize>, mut key: isize, mut value: isize) -> bool {
        let mut comma = 0;
        loop {
            if let Some(known) = self.member_lines.get(&(self.index + comma)) {
                return *known;
            }
            commas.push(self.index + comma);
            if !self.has_newline(comma + 1, key) {
                return false;
            }
            let end = self.skip_while(value, |letter| {
                !matches!(
                    letter,
                    ',' | '\n' | '\r' | '"' | '\'' | '“' | '”' | '{' | '[' | '}'
                )
            });
            if self.at(end) != Some(',') || self.scroll(value) >= end {
                return false;
            }
            comma = end;
            key = self.scroll(comma + 1);
            let after_key = self.skip_while(key, is_word);
            let colon = self.scroll(after_key);
            if after_key == key || self.at(colon) != Some(':') {
                return false;
            }
            value = self.scroll(colon + 1);
            if matches!(self.at(value), Some('"' | '{' | '[')) {
                return self.has_newline(comma + 1, key) && self.is_valid_up_to_brace(value);
            }
        }
    }

    fn has_newline(&self, start: isize, stop: isize) -> bool {
        self.slice(self.index + start, self.index + stop)
            .iter()
            .any(|letter| is_newline(*letter))
    }

    fn skip_while(&self, start: isize, belongs: impl Fn(char) -> bool) -> isize {
        let offsets = successors(Some(start), |offset| Some(offset + 1));
        let end = offsets
            .take_while(|offset| self.at(*offset).is_some_and(&belongs))
            .last()
            .map_or(start, |last| last + 1);
        self.work(end - start);
        end
    }

    fn is_valid_up_to_brace(&self, value: isize) -> bool {
        let start = self.index + value;
        self.work(LONGEST);
        match read_members(self.slice(start, start + LONGEST)) {
            Ok(is_valid) => is_valid,
            Err(Fault::Invalid) => false,
            Err(Fault::LeaveToPython) => {
                self.give_up();
                false
            }
        }
    }
}

fn skip_spaces(text: &[char]) -> &[char] {
    let length = text.iter().take_while(|letter| is_space(**letter)).count();
    text.get(length..).unwrap_or_default()
}

fn skip_value(text: &[char]) -> Result<&[char], Fault> {
    let (_, length) = read_first(text)?;
    Ok(skip_spaces(text.get(length..).unwrap_or_default()))
}

/// Whether a valid value, and then only keys with valid values, stand before a closing brace.
fn read_members(text: &[char]) -> Result<bool, Fault> {
    let mut rest = skip_value(text)?;
    while let Some((',', after)) = rest.split_first() {
        let key = skip_spaces(after);
        rest = if key.first() == Some(&'"') {
            skip_value(key)?
        } else {
            let length = key.iter().take_while(|letter| is_word(**letter)).count();
            if length == 0 {
                return Ok(false);
            }
            skip_spaces(key.get(length..).unwrap_or_default())
        };
        let Some((':', value)) = rest.split_first() else {
            return Ok(false);
        };
        rest = skip_value(skip_spaces(value))?;
    }
    Ok(rest.first() == Some(&'}'))
}
