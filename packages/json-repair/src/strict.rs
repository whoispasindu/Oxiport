//! Valid JSON, as Python's `json` module reads it.

use std::str::FromStr;

use crate::number::whole;
use crate::text::Text;
use crate::value::{Dict, Value};

const DEEPEST: usize = 100;

/// Why the text was not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It is not valid JSON.
    Invalid,
    /// Only Python can tell.
    LeaveToPython,
}

type Outcome<T> = Result<T, Fault>;

struct Reader<'a> {
    text: &'a [char],
    place: usize,
    depth: usize,
}

/// Reads the value at the start of a text, and tells where it ends.
pub fn read_first(text: &[char]) -> Outcome<(Value, usize)> {
    let mut reader = Reader {
        text,
        place: 0,
        depth: 0,
    };
    let value = reader.read()?;
    Ok((value, reader.place))
}

/// Reads a text that is one value with nothing but spaces around it.
pub fn read_all(text: &[char]) -> Outcome<Value> {
    let mut reader = Reader {
        text,
        place: 0,
        depth: 0,
    };
    reader.skip_spaces();
    let value = reader.read()?;
    reader.skip_spaces();
    if reader.place == text.len() {
        Ok(value)
    } else {
        Err(Fault::Invalid)
    }
}

impl Reader<'_> {
    fn rest(&self) -> &[char] {
        self.text.get(self.place..).unwrap_or_default()
    }

    fn here(&self) -> Option<char> {
        self.text.get(self.place).copied()
    }

    fn next(&mut self) -> Outcome<char> {
        let letter = self.here().ok_or(Fault::Invalid)?;
        self.place += 1;
        Ok(letter)
    }

    fn skip_spaces(&mut self) {
        while matches!(self.here(), Some(' ' | '\t' | '\n' | '\r')) {
            self.place += 1;
        }
    }

    fn read(&mut self) -> Outcome<Value> {
        match self.here() {
            Some('"') => self.read_text().map(Value::Text),
            Some('{') => self
                .nest(Self::read_dict)
                .map(|dict| Value::Dict(Box::new(dict))),
            Some('[') => self.nest(Self::read_list).map(Value::List),
            Some('t') => self.read_word("true", Value::Bool(true)),
            Some('f') => self.read_word("false", Value::Bool(false)),
            Some('n') => self.read_word("null", Value::Null),
            Some('N') => self.read_word("NaN", Value::Float(f64::NAN)),
            Some('I') => self.read_word("Infinity", Value::Float(f64::INFINITY)),
            Some('-') if self.text.get(self.place + 1) == Some(&'I') => {
                self.read_word("-Infinity", Value::Float(f64::NEG_INFINITY))
            }
            Some('-' | '0'..='9') => self.read_number(),
            _ => Err(Fault::Invalid),
        }
    }

    fn nest<T>(&mut self, work: impl FnOnce(&mut Self) -> Outcome<T>) -> Outcome<T> {
        self.place += 1;
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(Fault::LeaveToPython);
        }
        self.skip_spaces();
        let result = work(self)?;
        self.depth -= 1;
        Ok(result)
    }

    fn read_word(&mut self, word: &str, value: Value) -> Outcome<Value> {
        let end = self.place + word.len();
        let found = self.text.get(self.place..end).unwrap_or_default();
        if !found.iter().copied().eq(word.chars()) {
            return Err(Fault::Invalid);
        }
        self.place = end;
        Ok(value)
    }

    fn read_list(&mut self) -> Outcome<Vec<Value>> {
        let mut items = Vec::new();
        if self.here() == Some(']') {
            self.place += 1;
            return Ok(items);
        }
        while !self.is_last(items.len(), ']')? {
            items.push(self.read()?);
        }
        Ok(items)
    }

    fn read_dict(&mut self) -> Outcome<Dict> {
        let mut dict = Dict::default();
        if self.here() == Some('}') {
            self.place += 1;
            return Ok(dict);
        }
        let mut count = 0;
        while !self.is_last(count, '}')? {
            if self.here() != Some('"') {
                return Err(Fault::Invalid);
            }
            let key = self.read_text()?;
            self.skip_spaces();
            if self.next()? != ':' {
                return Err(Fault::Invalid);
            }
            self.skip_spaces();
            let value = self.read()?;
            dict.set(key, value);
            count += 1;
        }
        Ok(dict)
    }

    fn is_last(&mut self, count: usize, closing: char) -> Outcome<bool> {
        if count == 0 {
            return Ok(false);
        }
        self.skip_spaces();
        match self.next()? {
            ',' => {
                self.skip_spaces();
                Ok(false)
            }
            letter if letter == closing => Ok(true),
            _ => Err(Fault::Invalid),
        }
    }

    fn read_text(&mut self) -> Outcome<Text> {
        self.place += 1;
        let mut text = Text::default();
        loop {
            let plain = self
                .rest()
                .iter()
                .take_while(|letter| **letter > '\x1f' && !matches!(letter, '"' | '\\'));
            let length = plain.count();
            let end = self.place + length;
            text.push_all(self.text.get(self.place..end).unwrap_or_default());
            self.place = end;
            match self.next()? {
                '"' => return Ok(text),
                '\\' => text.push(self.read_escape()?),
                _ => return Err(Fault::Invalid),
            }
        }
    }

    fn read_escape(&mut self) -> Outcome<u32> {
        let plain = match self.next()? {
            letter @ ('"' | '\\' | '/') => letter,
            'b' => '\x08',
            'f' => '\x0c',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => {
                let first = self.read_code().ok_or(Fault::Invalid)?;
                return Ok(self.join_pair(first));
            }
            _ => return Err(Fault::Invalid),
        };
        Ok(u32::from(plain))
    }

    fn read_code(&mut self) -> Option<u32> {
        let digits = self.text.get(self.place..self.place + 4)?;
        let code = digits.iter().try_fold(0, |code, digit| {
            digit.to_digit(16).map(|digit| code * 16 + digit)
        })?;
        self.place += 4;
        Some(code)
    }

    fn join_pair(&mut self, first: u32) -> u32 {
        let start = self.place;
        if !(0xd800..0xdc00).contains(&first) || !self.rest().starts_with(&['\\', 'u']) {
            return first;
        }
        self.place += 2;
        match self.read_code() {
            Some(second @ 0xdc00..0xe000) => {
                0x1_0000 + (((first - 0xd800) << 10) | (second - 0xdc00))
            }
            _ => {
                self.place = start;
                first
            }
        }
    }

    fn skip_digits(&mut self) -> usize {
        let start = self.place;
        while self.here().is_some_and(|letter| letter.is_ascii_digit()) {
            self.place += 1;
        }
        self.place - start
    }

    fn read_number(&mut self) -> Outcome<Value> {
        let start = self.place;
        if self.here() == Some('-') {
            self.place += 1;
        }
        if self.here() == Some('0') {
            self.place += 1;
        } else if self.skip_digits() == 0 {
            return Err(Fault::Invalid);
        }
        let end = self.place;
        self.skip_part(&['.']);
        self.skip_part(&['e', 'E']);
        let number: String = self
            .text
            .get(start..self.place)
            .unwrap_or_default()
            .iter()
            .collect();
        if end == self.place {
            let value = whole(&number).map_err(|_| Fault::LeaveToPython)?;
            return value.ok_or(Fault::Invalid);
        }
        f64::from_str(&number)
            .map(Value::Float)
            .map_err(|_| Fault::Invalid)
    }

    fn skip_part(&mut self, starts: &[char]) {
        let start = self.place;
        if self.here().is_some_and(|letter| starts.contains(&letter)) {
            self.place += 1;
            if starts.len() > 1 && matches!(self.here(), Some('+' | '-')) {
                self.place += 1;
            }
            if self.skip_digits() == 0 {
                self.place = start;
            }
        }
    }
}
