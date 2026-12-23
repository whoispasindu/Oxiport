//! Objects without keys that are something else.

use crate::chars::{QUOTES, is_quote, is_space};
use crate::cursor::{Parser, Place};
use crate::stop::{Outcome, Stop};
use crate::value::Value;

const ESCAPED: &str = "Parsed object is empty but the input starts like an escaped object key, normalizing and reparsing it as an object";
const SEPARATOR: &str = "Parsed object is empty but the input still contains an object-style separator, keeping object repair";
const AS_ARRAY: &str = "Parsed object is empty, we will try to parse this as an array instead";

enum Repair {
    Keep,
    Object(Vec<char>),
    Array,
}

impl Parser {
    /// Reads the text of an empty object again as what it may have been.
    pub fn repair_empty(&mut self, start: isize) -> Outcome<Option<Value>> {
        if self.index - start <= 2 {
            return Ok(None);
        }
        self.work(self.index - start);
        let body = self.slice(start, self.index - 1);
        if self.at(-1) == Some('}') && without_comments(body).into_iter().all(is_space) {
            return Ok(None);
        }
        if self.options.strict {
            return Err(Stop::Refused(
                "Parsed object is empty but contains extra characters in strict mode.",
            ));
        }
        let value = match self.classify_empty(start) {
            Repair::Keep => return Ok(None),
            Repair::Object(text) => {
                self.replace(start - 1, self.index + 1, text);
                self.index = start;
                self.within(Place::Key, |parser| parser.nest(4, Self::read_object))?
            }
            Repair::Array => {
                self.log(AS_ARRAY);
                self.index = start;
                self.within(Place::Key, |parser| {
                    parser.nest(4, |parser| parser.read_array(']').map(Value::List))
                })?
            }
        };
        self.deferred.push(Place::Key);
        Ok(Some(value))
    }

    fn classify_empty(&mut self, start: isize) -> Repair {
        let whole = self.slice(start - 1, self.index + 1);
        let body = whole.get(1..).unwrap_or_default();
        let body = body.strip_suffix(&['}']).unwrap_or(body);
        let body = trim_start(body);
        if body.is_empty() {
            return Repair::Keep;
        }
        let is_escaped = ['"', '\''].iter().any(|quote| {
            body.starts_with(&['\\', *quote])
                && body.windows(3).any(|part| part == ['\\', *quote, ':'])
        });
        if is_escaped {
            let text = without_escapes(whole);
            self.log(ESCAPED);
            return Repair::Object(text);
        }
        let body = without_comments(body);
        let body = trim_start(&body);
        if body.is_empty() {
            return Repair::Keep;
        }
        if has_colon(body) {
            self.log(SEPARATOR);
            return Repair::Keep;
        }
        Repair::Array
    }
}

fn trim_start(text: &[char]) -> &[char] {
    let length = text.iter().take_while(|letter| is_space(**letter)).count();
    text.get(length..).unwrap_or_default()
}

fn without_escapes(text: &[char]) -> Vec<char> {
    let mut plain = Vec::with_capacity(text.len());
    for letter in text {
        if matches!(letter, '"' | '\'') && plain.last() == Some(&'\\') {
            plain.pop();
        }
        plain.push(*letter);
    }
    plain
}

fn has_colon(text: &[char]) -> bool {
    let mut quote = None;
    let mut slashes = 0;
    for letter in text.iter().copied() {
        if letter == '\\' {
            slashes += 1;
            continue;
        }
        if slashes % 2 == 0 {
            match quote {
                Some(open) if open == letter => quote = None,
                Some(_) => {}
                None if is_quote(Some(letter)) => quote = Some(letter),
                None if letter == ':' => return true,
                None => {}
            }
        }
        slashes = 0;
    }
    false
}

fn without_comments(text: &[char]) -> Vec<char> {
    let mut plain = Vec::with_capacity(text.len());
    let mut quote = None;
    let mut slashes = 0;
    let mut rest = text;
    while let [letter, after @ ..] = rest {
        let is_escaped = slashes % 2 != 0;
        slashes = if *letter == '\\' { slashes + 1 } else { 0 };
        let length = match (letter, after.first()) {
            ('\\', _) => 0,
            _ if quote.is_some() => {
                quote = quote.filter(|open| open != letter || is_escaped);
                0
            }
            _ if QUOTES.contains(letter) && !is_escaped => {
                quote = Some(*letter);
                0
            }
            ('#', _) | ('/', Some('/')) => rest
                .iter()
                .position(|letter| matches!(letter, '\n' | '\r'))
                .unwrap_or(rest.len()),
            ('/', Some('*')) => {
                let inside = rest.get(2..).unwrap_or_default();
                let end = inside.windows(2).position(|pair| pair == ['*', '/']);
                end.map_or(rest.len(), |end| end + 4)
            }
            _ => 0,
        };
        if length == 0 {
            plain.push(*letter);
        }
        rest = rest.get(length.max(1)..).unwrap_or_default();
    }
    plain
}
