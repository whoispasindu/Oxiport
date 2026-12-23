//! Numbers, and text that looks like one.

use crate::chars::{is_alpha, is_space};
use crate::cursor::{Parser, Place};
use crate::stop::{Outcome, Stop};
use crate::text::Text;
use crate::value::Value;

const MOST_DIGITS: usize = 640;

/// Python's `int` for a text of digits with an optional sign.
///
/// Very long numbers are left to Python, where a program can limit their length.
pub fn whole(text: &str) -> Outcome<Option<Value>> {
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => ("-", text.get(1..).unwrap_or_default()),
        Some(b'+') => ("", text.get(1..).unwrap_or_default()),
        _ => ("", text),
    };
    if digits.is_empty() || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return Ok(None);
    }
    if digits.len() > MOST_DIGITS {
        return Err(Stop::LeaveToPython);
    }
    let number = format!("{sign}{}", digits.trim_start_matches('0'));
    Ok(Some(match digits.bytes().all(|digit| digit == b'0') {
        true => Value::Int(0),
        false => number.parse().map_or(Value::Long(number), Value::Int),
    }))
}

impl Parser {
    /// Reads a number, or the text that starts like one.
    pub fn read_number(&mut self) -> Outcome<Value> {
        let start = self.index;
        let mut number = self.collect_number()?;
        if self.here().is_some_and(is_alpha) {
            self.index = start;
            return self.read_string();
        }
        let has_comma = number.ends_with(',');
        if has_comma {
            number.pop();
            self.index -= 1;
        }
        if let Some(length) = without_exponent(&number) {
            self.log("Discarded dangling exponent from number");
            if self.options.strict {
                return Err(Stop::Refused("Dangling exponent in strict mode."));
            }
            number.truncate(length);
        } else if !has_comma && number.ends_with(['+', '-', 'e', 'E', '/']) {
            number.pop();
            self.index -= 1;
        }
        let value = if number.contains(',') {
            None
        } else if number.contains(['.', 'e', 'E']) {
            number.parse().ok().map(Value::Float)
        } else {
            whole(&number)?
        };
        Ok(value.unwrap_or_else(|| Value::Text(Text::from(number.as_str()))))
    }

    fn collect_number(&mut self) -> Outcome<String> {
        let mut number = String::new();
        while let Some(letter) = self.here() {
            let is_part = matches!(letter, '0'..='9' | '-' | '.' | 'e' | 'E' | '/' | ',' | '_')
                || letter == '+' && number.ends_with(['e', 'E']);
            if !is_part || letter == ',' && self.is_in(Place::Array) {
                break;
            }
            if letter == ',' && self.is_in(Place::Member) && self.at(1) == Some(',') {
                self.log("Found consecutive commas after an object number");
                if self.options.strict {
                    return Err(Stop::Refused(
                        "Consecutive commas after an object number in strict mode.",
                    ));
                }
                self.skip_stray_number();
                break;
            }
            if letter != '_' {
                number.push(letter);
            }
            self.index += 1;
        }
        Ok(number)
    }

    fn skip_stray_number(&mut self) {
        let skip = |mut offset, is_skipped: fn(char) -> bool| {
            while self.at(offset).is_some_and(is_skipped) {
                offset += 1;
            }
            offset
        };
        let start = skip(2, is_space);
        let end = skip(start, |letter| letter.is_ascii_digit());
        let comma = skip(end, is_space);
        if end == start || self.at(comma) != Some(',') {
            return;
        }
        if matches!(self.at(skip(comma + 1, is_space)), Some('"' | '\'')) {
            self.log("Discarded stray number between object fields");
            self.index += comma;
        }
    }
}

fn without_exponent(number: &str) -> Option<usize> {
    let number = number.strip_suffix(['+', '-']).unwrap_or(number);
    let start = number.strip_suffix(['e', 'E'])?;
    start.parse::<f64>().ok().map(|_| start.len())
}
