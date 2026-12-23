//! Values, and the text around them.

use std::mem::take;

use crate::chars::{is_alpha, is_digit, is_quote, is_space};
use crate::cursor::Parser;
use crate::stop::{Outcome, Stop};
use crate::strict::{self, Fault};
use crate::value::Value;

impl Parser {
    /// Reads the whole text.
    pub fn read(&mut self) -> Outcome<Value> {
        let mut last = self.read_value()?;
        if self.index >= self.end() {
            return Ok(last);
        }
        self.log("The parser returned early, checking if there's more json elements");
        let mut values = Vec::new();
        while self.index < self.end() {
            self.context.clear();
            self.deferred.clear();
            let has_comma = self.is_after_comma();
            let start = self.index;
            let value = self.read_value()?;
            if self.options.strict && self.index > start {
                return Err(Stop::Refused(
                    "Multiple top-level JSON elements found in strict mode.",
                ));
            }
            if !value.is_truthy() {
                self.index += 1;
                continue;
            }
            let is_update = !has_comma && last.is_alike(&value);
            if !is_update && last.is_truthy() {
                values.push(last);
            }
            last = value;
        }
        if values.is_empty() {
            self.log("There were no more elements, returning the element without the array");
            return Ok(last);
        }
        values.push(last);
        Ok(Value::List(values))
    }

    fn is_after_comma(&self) -> bool {
        let before = self.slice(0, self.index).iter();
        self.at(self.scroll(0)) == Some(',')
            || before.rev().find(|letter| !is_space(**letter)) == Some(&',')
    }

    /// Reads the next value, or nothing at the end of the text.
    pub fn read_value(&mut self) -> Outcome<Value> {
        self.nest(1, |parser| {
            if parser.deferred.is_empty() {
                return parser.read_next();
            }
            let deferred = take(&mut parser.deferred);
            let depth = parser.context.len();
            parser.context.extend(deferred);
            let value = parser.read_value()?;
            parser.context.truncate(depth);
            Ok(value)
        })
    }

    fn read_next(&mut self) -> Outcome<Value> {
        let is_top = self.context.is_empty();
        let mut may_miss_brace = self.index == 0 && is_top;
        while let Some(letter) = self.here() {
            if is_top
                && matches!(letter, '{' | '[')
                && let Some(value) = self.read_valid_rest()?
            {
                return Ok(value);
            }
            match letter {
                '{' => {
                    self.index += 1;
                    return self.nest(2, Self::read_object);
                }
                '[' => {
                    self.index += 1;
                    let items = self.nest(2, |parser| parser.read_array(']'))?;
                    return Ok(Value::List(items));
                }
                '(' if !is_top || self.starts_group() => return self.read_group(),
                '(' => {}
                _ if !is_top && (is_quote(Some(letter)) || is_alpha(letter)) => {
                    return self.read_string();
                }
                _ if !is_top && (is_digit(letter) || matches!(letter, '-' | '.')) => {
                    return self.read_number();
                }
                '#' | '/' => return self.read_comment(),
                _ if may_miss_brace && is_quote(Some(letter)) => {
                    may_miss_brace = false;
                    if let Some(value) = self.read_without_brace(letter)? {
                        return Ok(value);
                    }
                }
                _ => {}
            }
            self.index += 1;
        }
        Ok(Value::nothing())
    }

    fn read_valid_rest(&mut self) -> Outcome<Option<Value>> {
        if !self.options.suffix || self.tried_suffix || !self.has_more_after_first() {
            return Ok(None);
        }
        self.tried_suffix = true;
        let rest = self.slice(self.index, self.end());
        match strict::read_first(rest) {
            Ok((value, length)) => {
                self.index += length.cast_signed();
                Ok(Some(value))
            }
            Err(Fault::Invalid) => Ok(None),
            Err(Fault::LeaveToPython) => Err(Stop::LeaveToPython),
        }
    }

    fn has_more_after_first(&self) -> bool {
        if self.index != 0 {
            return true;
        }
        let mut open = Vec::new();
        let mut is_text = false;
        let mut is_escaped = false;
        for (place, letter) in (1..).zip(self.whole()) {
            if is_text {
                is_text = is_escaped || *letter != '"';
                is_escaped = !is_escaped && *letter == '\\';
                continue;
            }
            match letter {
                '"' => is_text = true,
                '{' => open.push('}'),
                '[' => open.push(']'),
                '}' | ']' => {
                    if open.pop() != Some(*letter) {
                        return false;
                    }
                    if open.is_empty() {
                        let mut rest = self.slice(place, self.end()).iter();
                        let next = rest.find(|letter| !is_space(**letter));
                        return next.is_some_and(|letter| *letter != ',');
                    }
                }
                _ => {}
            }
        }
        false
    }

    fn read_without_brace(&mut self, quote: char) -> Outcome<Option<Value>> {
        let before = self.slice(0, self.index);
        if !before.iter().all(|letter| is_space(*letter)) {
            return Ok(None);
        }
        let colon = self.scroll(self.find(&[quote], 1) + 1);
        let last = self.scroll_back(self.end() - self.index - 1);
        if self.at(colon) != Some(':') || self.at(last) != Some('}') {
            return Ok(None);
        }
        let text: Vec<char> = std::iter::once(&'{').chain(self.whole()).copied().collect();
        let value = match strict::read_all(&text) {
            Ok(value) => value,
            Err(Fault::Invalid) => return Ok(None),
            Err(Fault::LeaveToPython) => return Err(Stop::LeaveToPython),
        };
        if self.options.strict {
            return Err(Stop::Refused(
                "Missing opening object brace in strict mode.",
            ));
        }
        self.log("Inserted missing opening object brace");
        self.index = self.end();
        Ok(Some(value))
    }
}
