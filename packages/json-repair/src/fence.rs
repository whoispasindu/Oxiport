//! Braces, code fences and brackets inside strings.

use crate::body::{Step, next_after};
use crate::chars::{is_digit, is_quote, is_space};
use crate::cursor::{Parser, Place};
use crate::draft::Draft;

const MISSING_QUOTE: &str =
    "While parsing a string, inferred a missing closing quote before the object end";
const NO_QUOTE: &str = "While parsing a string missing the left delimiter in object value context, we found a , or } and we couldn't determine that a right delimiter was present. Stopping here";
const TEXT_FENCE: &str = "While parsing a string in object value context, we found a literal fenced snippet after }, keeping it in the string";
const END_FENCE: &str = "While parsing a string in object value context, we found a } that closes the object before code fences, stopping here";
const LAST_BRACE: &str = "While parsing a string in object value context, we found a } that closes the object, stopping here";

fn partner(opening: char) -> Option<char> {
    match opening {
        '[' => Some(']'),
        '{' => Some('}'),
        '(' => Some(')'),
        _ => None,
    }
}

fn closing_quote(opening: char) -> char {
    if opening == '“' { '”' } else { opening }
}

impl Parser {
    /// Decides about a `}` in the value of an object.
    pub fn at_brace(&mut self, draft: &mut Draft) -> Step {
        let end = Step::End(Some('}'));
        if !self.options.stable {
            let has_quote = draft.ends_with(draft.closing);
            if has_quote && self.closes_everything(draft) {
                self.log(MISSING_QUOTE);
                return end;
            }
            if !has_quote && draft.braces > 0 {
                return self.keep(draft, '}');
            }
            if !has_quote && self.brace_ends_string(draft) {
                return end;
            }
        }
        let next = self.scroll(1);
        if (0..3).all(|offset| self.at(next + offset) == Some('`')) {
            if self.is_fence_in_string(draft, next) {
                self.log(TEXT_FENCE);
                return self.keep(draft, '}');
            }
            self.log(END_FENCE);
            return end;
        }
        if self.at(next).is_none() {
            self.log(LAST_BRACE);
            return end;
        }
        Step::Pass
    }

    fn closes_everything(&self, draft: &Draft) -> bool {
        let next = self.scroll(1);
        draft.has_closed_quote
            && draft.braces == 0
            && self.is_inside(Place::Array)
            && self.at(next) == Some(']')
            && next_after(self, next).is_none()
    }

    fn brace_ends_string(&mut self, draft: &mut Draft) -> bool {
        let quote = draft.look(self, &[draft.closing], 1);
        let has_end = if self.at(quote).is_none() {
            let colon = draft.look(self, &[':'], 1);
            if self.at(colon).is_some() {
                return true;
            }
            let next = self.scroll(1);
            self.find(&['}'], next) - next > 1
        } else {
            self.has_quote_after(draft, quote)
        };
        if has_end || self.at(1) == Some('\\') {
            return false;
        }
        self.log(NO_QUOTE);
        true
    }

    fn has_quote_after(&self, draft: &Draft, quote: isize) -> bool {
        let after = self.scroll(quote + 1);
        if matches!(self.at(after), Some(',' | '}') | None) {
            return true;
        }
        let opening = self.find(&[draft.opening], after);
        self.at(opening).is_none() || next_after(self, opening).is_some_and(|letter| letter != ':')
    }

    fn is_fence_in_string(&self, draft: &mut Draft, fence: isize) -> bool {
        let mut start = fence + 3;
        let next = self.skip_comments(start);
        let mut has_container = false;
        if self
            .at(next)
            .is_some_and(|letter| partner(letter).is_some())
            && let Some(end) = self.skip_container(next)
        {
            if self.is_before_next_member(end) {
                return false;
            }
            has_container = true;
            start = end;
        }
        let mut quote = self.find(&[draft.closing], start);
        while self.at(quote) == Some(draft.closing) {
            if matches!(next_after(self, quote), Some(',' | '}' | ']') | None) {
                draft.expects_container |= has_container;
                return true;
            }
            quote = self.find(&[draft.closing], quote + 1);
        }
        false
    }

    fn is_before_next_member(&self, offset: isize) -> bool {
        let next = self.scroll(offset);
        match self.at(next) {
            Some('}') | None => true,
            Some(',') => {
                let member = self.skip_comments(next + 1);
                matches!(self.at(member), Some('}') | None) || self.is_member(member)
            }
            Some(_) => false,
        }
    }

    /// Whether a comma and another member follow the quote at this offset.
    pub fn is_before_member(&self, quote: isize) -> bool {
        let comma = self.scroll(quote + 1);
        self.at(comma) == Some(',') && self.is_member(self.skip_comments(comma + 1))
    }

    fn is_member(&self, offset: isize) -> bool {
        match self.at(offset) {
            None => false,
            Some(letter) if is_quote(Some(letter)) => {
                let closing = closing_quote(letter);
                let end = self.find(&[closing], offset + 1);
                self.at(end) == Some(closing) && next_after(self, end) == Some(':')
            }
            Some(_) => self.is_bare_key(offset),
        }
    }

    /// The offset after the brackets that start at this one, or nothing if they stay open.
    pub fn skip_container(&self, offset: isize) -> Option<isize> {
        let mut stack = vec![partner(self.at(offset)?)?];
        let mut place = offset + 1;
        loop {
            self.work(1);
            let letter = self.at(place)?;
            if is_quote(Some(letter)) {
                let closing = closing_quote(letter);
                place = self.find(&[closing], place + 1);
                self.at(place)?;
            } else if let Some(closing) = partner(letter)
                && self.starts_container(place, letter)
            {
                stack.push(closing);
            } else if stack.last() == Some(&letter) {
                stack.pop();
                if stack.is_empty() {
                    return Some(place + 1);
                }
            }
            place += 1;
        }
    }

    fn starts_container(&self, offset: isize, opening: char) -> bool {
        let start = self.index;
        let before = self
            .slice(start, start + offset)
            .iter()
            .rfind(|letter| !is_space(**letter));
        let Some(before) = before.copied() else {
            self.work(offset);
            return true;
        };
        if partner(before).is_some() {
            return true;
        }
        if !matches!(before, ',' | ':') {
            return false;
        }
        let place = self.scroll(offset + 1);
        let next = self.at(place);
        if opening == '{' {
            return next == Some('}') || is_quote(next) || before == ':' && self.is_bare_key(place);
        }
        is_quote(next)
            || next.is_some_and(|letter| "])-[{(tfn".contains(letter) || is_digit(letter))
    }

    fn skip_comments(&self, offset: isize) -> isize {
        let mut place = self.scroll(offset);
        loop {
            place = match (self.at(place), self.at(place + 1)) {
                (Some('#'), _) | (Some('/'), Some('/')) => self.skip_line(place),
                (Some('/'), Some('*')) => {
                    let rest = self.slice(self.index + place + 2, self.end());
                    let Some(length) = rest.windows(2).position(|pair| pair == ['*', '/']) else {
                        return self.end() - self.index;
                    };
                    place + length.cast_signed() + 4
                }
                _ => return place,
            };
            place = self.scroll(place);
        }
    }

    fn skip_line(&self, offset: isize) -> isize {
        let rest = self.slice(self.index + offset, self.end());
        let length = rest
            .iter()
            .position(|letter| matches!(letter, '\n' | '\r'))
            .unwrap_or(rest.len());
        offset + length.cast_signed()
    }
}
