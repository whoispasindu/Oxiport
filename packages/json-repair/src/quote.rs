//! Quotes that may or may not end a string.

use crate::body::{Step, next_after};
use crate::chars::is_alpha;
use crate::cursor::{Parser, Place};
use crate::draft::Draft;

const NEXT_KEY: &str = "In a string with missing quotes and object value context, I found a delimeter but it turns out it was the beginning on the next key. Stopping here.";
const MISPLACED: &str = "While parsing a string, we found a misplaced quote that would have closed the string but has a different meaning here, ignoring it";
const QUOTED_ITEM: &str = "While parsing a string in Array context, we detected a quoted section that would have closed the string but has a different meaning here, ignoring it";
const QUOTED_KEY: &str = "While parsing a string in Object Key context, we detected a quoted section that would have closed the string but has a different meaning here, ignoring it";

impl Parser {
    /// Decides about a quote that would end the string.
    pub fn at_quote(&mut self, draft: &mut Draft, letter: char) -> Step {
        if draft.is_doubled && self.at(1) == Some(draft.closing) {
            self.log("While parsing a string, we found a doubled quote, ignoring it");
            self.index += 1;
            return Step::Go(Some(letter));
        }
        if draft.is_bare && self.is_in(Place::Member) {
            return self.at_quote_after_bare(draft);
        }
        if draft.has_open_quote {
            draft.has_open_quote = false;
            draft.has_closed_quote = true;
            return self.keep(draft, letter);
        }
        let next = self.find_boundary(draft);
        if self.at(next) == Some(',') && self.is_in(Place::Member) {
            let quote = self.find(&[draft.closing], next + 1);
            if matches!(next_after(self, quote), Some('}' | ',')) {
                self.log(MISPLACED);
                return self.keep(draft, letter);
            }
            return Step::Pass;
        }
        if self.at(next) == Some(draft.closing) && self.at(next - 1) != Some('\\') {
            return self.at_first_of_two(draft, letter, next);
        }
        Step::Pass
    }

    fn at_quote_after_bare(&mut self, draft: &Draft) -> Step {
        let quotes = [draft.closing, draft.opening];
        let rest = self.slice(self.index + 1, self.end());
        let Some(length) = rest.iter().position(|letter| quotes.contains(letter)) else {
            self.work(rest.len().cast_signed());
            return Step::Pass;
        };
        self.work(length.cast_signed());
        if next_after(self, length.cast_signed() + 1) != Some(':') {
            return Step::Pass;
        }
        self.index -= 1;
        let next = self.here();
        self.log(NEXT_KEY);
        Step::End(next)
    }

    fn find_boundary(&self, draft: &Draft) -> isize {
        let is_key = self.is_inside(Place::Key);
        let is_member = self.is_inside(Place::Member);
        let is_item = self.is_inside(Place::Array);
        let mut stops_at_comma = self.is_in(Place::Member);
        let rest = self.slice(self.index + 1, self.end());
        let length = rest.iter().position(|letter| {
            if *letter == draft.closing || *letter == draft.opening {
                return true;
            }
            stops_at_comma = stops_at_comma && !is_alpha(*letter);
            match letter {
                ':' => is_key,
                '}' => is_key || is_member,
                ']' => is_item,
                ',' => is_item || stops_at_comma,
                _ => false,
            }
        });
        let length = length.unwrap_or(rest.len()).cast_signed();
        self.work(length);
        length + 1
    }

    fn at_first_of_two(&mut self, draft: &mut Draft, letter: char, second: isize) -> Step {
        let is_member = self.is_in(Place::Member);
        let starts_member = is_member && self.is_before_member(second);
        if self.has_only_spaces_until(second) && !starts_member {
            return Step::End(Some(letter));
        }
        match self.context.last().copied() {
            Some(Place::Member) if starts_member => {
                self.log(MISPLACED);
                self.keep(draft, letter)
            }
            Some(Place::Member) if !self.is_before_colon(draft, second) => {
                self.log(MISPLACED);
                draft.has_open_quote = !draft.has_open_quote;
                self.keep(draft, letter)
            }
            Some(Place::Array) if self.are_quotes_paired(draft.closing, second) => {
                self.log(QUOTED_ITEM);
                draft.has_open_quote = !draft.has_open_quote;
                self.keep(draft, letter)
            }
            Some(Place::Array) => Step::End(Some(letter)),
            Some(Place::Key) => {
                self.log(QUOTED_KEY);
                self.keep(draft, letter)
            }
            _ => Step::Pass,
        }
    }

    fn is_before_colon(&self, draft: &Draft, second: isize) -> bool {
        let mut offset = self.find(&[draft.closing], second + 1) + 1;
        let start = offset;
        while let Some(letter) = self.at(offset) {
            let is_end = match letter {
                ':' => return true,
                ',' | ']' | '}' => true,
                _ => letter == draft.closing && self.at(offset - 1) != Some('\\'),
            };
            if is_end {
                break;
            }
            offset += 1;
        }
        self.work(offset - start);
        false
    }
}
