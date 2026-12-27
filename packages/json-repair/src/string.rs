//! Strings: how they start and end.

use crate::body::next_after;
use crate::chars::{is_alnum, is_quote, is_space};
use crate::cursor::{Parser, Place};
use crate::draft::Draft;
use crate::stop::{Outcome, Stop};
use crate::text::Text;
use crate::value::Value;

const LITERALS: [(&str, Value); 4] = [
    ("true", Value::Bool(true)),
    ("false", Value::Bool(false)),
    ("null", Value::Null),
    ("none", Value::Null),
];

const DOUBLED_AGAIN: &str =
    "While parsing a string, we found a doubled quote and then a quote again, ignoring it";
const DOUBLED_BEFORE: &str = "While parsing a string, we found a doubled quote but also another quote afterwards, ignoring it";
const DOUBLED_MISTAKE: &str =
    "While parsing a string, we found a doubled quote but it was a mistake, removing one quote";
const EMPTY_BLOCK: &str = "While parsing a string, we found code fences but they did not enclose valid JSON, continuing parsing the string";
const COMMENT_KEY: &str = "While parsing a string, handling an extreme corner case in which the LLM added a comment instead of valid string, invalidate the string and return an empty value";

impl Parser {
    /// Reads a string, or the value that stands in its place.
    pub fn read_string(&mut self) -> Outcome<Value> {
        if matches!(self.here(), Some('#' | '/')) {
            return self.read_comment();
        }
        let start = self.index;
        while self
            .here()
            .is_some_and(|letter| !is_quote(Some(letter)) && !is_alnum(letter))
        {
            self.index += 1;
        }
        self.work(self.index - start);
        let Some(letter) = self.here() else {
            return Ok(Value::nothing());
        };
        if let Some(simple) = self.read_simple_string() {
            return Ok(Value::Text(simple));
        }
        let mut draft = match letter {
            '\'' => Draft::new('\'', '\''),
            '“' => Draft::new('“', '”'),
            _ => Draft::new('"', '"'),
        };
        if !is_quote(Some(letter)) {
            if let Some(value) = self.read_literal(letter) {
                return Ok(value);
            }
            self.log("While parsing a string, we found a literal instead of a quote");
            draft.is_bare = true;
        } else {
            self.index += 1;
        }
        if self.here() == Some('`') {
            if let Some(value) = self.read_block()? {
                return Ok(value);
            }
            self.log(EMPTY_BLOCK);
        }
        if self.here() == Some(draft.opening) && self.is_empty_string(&mut draft)? {
            return Ok(Value::nothing());
        }
        let last = self.read_body(&mut draft);
        Ok(Value::Text(self.finish_string(draft, last)))
    }

    fn read_simple_string(&mut self) -> Option<Text> {
        if self.here() != Some('"') {
            return None;
        }
        let rest = self.slice(self.index + 1, self.end());
        let length = rest
            .iter()
            .position(|letter| matches!(letter, '"' | '\\' | '\n' | '\r'))?;
        let (inside, after) = rest.split_at_checked(length)?;
        if after.first() != Some(&'"') {
            return None;
        }
        let spaces = after
            .iter()
            .skip(1)
            .take_while(|letter| is_space(**letter))
            .count();
        let next = after.get(spaces + 1).copied();
        let is_end = match self.context.last() {
            Some(Place::Key) => {
                let offset = (length + spaces).cast_signed() + 2;
                next == Some(':')
                    || next == Some(',') && !self.options.stable && self.has_member_after(offset)
            }
            Some(Place::Member) => matches!(next, Some(',' | '}') | None),
            Some(Place::Array) => matches!(next, Some(',' | ']') | None),
            None => next.is_none(),
        };
        if !is_end {
            return None;
        }
        let text = inside.iter().copied().collect();
        self.index += length.cast_signed() + 2;
        Some(text)
    }

    fn read_literal(&mut self, first: char) -> Option<Value> {
        if self.is_in(Place::Key) || !matches!(first.to_ascii_lowercase(), 't' | 'f' | 'n') {
            return None;
        }
        for (name, value) in LITERALS {
            let length = name.len().cast_signed();
            let word = self.slice(self.index, self.index + length);
            if !word.iter().map(char::to_ascii_lowercase).eq(name.chars()) {
                continue;
            }
            let next = self.at(length);
            if next.is_none_or(|next| is_space(next) || matches!(next, ',' | ')' | ']' | '}')) {
                self.index += length;
                if name == "none" {
                    self.log("Converted unquoted Python None literal to JSON null");
                }
                return Some(value);
            }
        }
        None
    }

    fn read_block(&mut self) -> Outcome<Option<Value>> {
        if !self
            .slice(self.index, self.index + 7)
            .iter()
            .copied()
            .eq("```json".chars())
        {
            return Ok(None);
        }
        let end = self.index + self.find(&['`'], 7);
        if self.slice(end, end + 3) != ['`'; 3] {
            return Ok(None);
        }
        self.index += 7;
        let value = self.nest(6, Self::read_value)?;
        Ok(Some(value).filter(|value| !matches!(value, Value::Bool(false))))
    }

    fn is_empty_string(&mut self, draft: &mut Draft) -> Outcome<bool> {
        let next = self.at(1);
        let is_end = match self.context.last() {
            Some(Place::Key) => next == Some(':'),
            Some(Place::Member) => matches!(next, Some(',' | '}')),
            Some(Place::Array) => matches!(next, Some(',' | ']')),
            None => false,
        };
        if is_end {
            self.index += 1;
            return Ok(true);
        }
        if next == Some(draft.opening) {
            self.log(DOUBLED_AGAIN);
            if self.options.strict {
                return Err(Stop::Refused(
                    "Found doubled quotes followed by another quote.",
                ));
            }
            return Ok(true);
        }
        let quote = self.find(&[draft.closing], 1);
        if self.at(quote + 1) == Some(draft.closing) {
            self.log("While parsing a string, we found a valid starting doubled quote");
            draft.is_doubled = true;
            self.index += 1;
            return Ok(false);
        }
        if self.at(quote) == Some(draft.closing) && self.starts_with_span(draft, quote) {
            self.log("While parsing a string, we found a leading quote that starts a quoted span, keeping it");
            draft.push(u32::from(draft.opening));
            draft.has_open_quote = true;
            self.index += 1;
            return Ok(false);
        }
        self.drop_second_quote()
    }

    fn starts_with_span(&self, draft: &Draft, quote: isize) -> bool {
        let outer = self.find(&[draft.closing], quote + 1);
        self.is_in(Place::Member)
            && !self.has_only_spaces_until(quote)
            && self.at(outer) == Some(draft.closing)
            && matches!(next_after(self, outer), Some(',' | '}') | None)
    }

    fn drop_second_quote(&mut self) -> Outcome<bool> {
        let next = next_after(self, 0);
        if is_quote(next) || matches!(next, Some('{' | '[')) {
            self.log(DOUBLED_BEFORE);
            if self.options.strict {
                return Err(Stop::Refused(
                    "Found doubled quotes followed by another quote while parsing a string.",
                ));
            }
            self.index += 1;
            return Ok(true);
        }
        if !matches!(next, Some(',' | ']' | '}')) {
            self.log(DOUBLED_MISTAKE);
            self.index += 1;
        }
        Ok(false)
    }

    fn finish_string(&mut self, draft: Draft, last: Option<char>) -> Text {
        let (closing, is_bare) = (draft.closing, draft.is_bare);
        if is_bare && self.is_in(Place::Key) && last.is_some_and(is_space) {
            self.log(COMMENT_KEY);
            self.skip_spaces();
            if !matches!(self.here(), Some(':' | ',')) {
                return Text::default();
            }
        }
        let mut codes = draft.finish();
        if last == Some(closing) {
            self.index += 1;
        } else if !self.options.stable {
            self.log("While parsing a string, we missed the closing quote, ignoring");
            trim_end(&mut codes);
        }
        if !self.options.stable && (is_bare || codes.last() == Some(&u32::from('\n'))) {
            trim_end(&mut codes);
        }
        codes.into_iter().collect()
    }
}

fn trim_end(codes: &mut Vec<u32>) {
    let is_blank = |code: &u32| char::from_u32(*code).is_some_and(is_space);
    let length = codes.iter().rposition(|code| !is_blank(code));
    codes.truncate(length.map_or(0, |last| last + 1));
}
