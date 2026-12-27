//! Commas in the strings of an object.

use crate::body::next_after;
use crate::chars::{is_alnum, is_digit, is_quote, is_space};
use crate::cursor::Parser;
use crate::draft::Draft;

/// What a comma means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comma {
    /// Brackets that belong to the string follow.
    Container,
    /// The next key follows.
    Member,
    /// It belongs to the string.
    Text,
    /// It belongs to the string, and so does the rest of the text.
    Endless,
}

fn member_if(is_member: bool) -> Comma {
    if is_member {
        Comma::Member
    } else {
        Comma::Text
    }
}

impl Parser {
    /// Finds out what the comma at this place means.
    pub fn classify_comma(&mut self, draft: &mut Draft) -> Comma {
        let start = self.scroll(1);
        let Some(next) = self.at(start).filter(|letter| *letter != '}') else {
            return Comma::Member;
        };
        if is_quote(Some(next)) {
            let quote = self.find(&[next], start + 1);
            return member_if(self.at(quote).is_some() && next_after(self, quote) == Some(':'));
        }
        if next == '`' {
            return member_if(self.at(self.skip_word(start + 1)) == Some(':'));
        }
        if is_alnum(next) || next == '_' {
            let colon = self.skip_word(start);
            if self.at(colon) == Some(':')
                && (draft.is_bare && self.starts_member_lines(start, colon + 1)
                    || self.is_value(draft, colon + 1))
            {
                return Comma::Member;
            }
        }
        if matches!(next, '{' | '[') {
            return Comma::Container;
        }
        self.classify_far_comma(draft, start)
    }

    fn classify_far_comma(&self, draft: &mut Draft, start: isize) -> Comma {
        let special = draft.look(self, &['"', '\'', '“', '”', '{', '['], start);
        let Some(letter) = self.at(special) else {
            return Comma::Endless;
        };
        if matches!(letter, '{' | '[') {
            return Comma::Text;
        }
        let quote = draft.look(self, &[letter], special + 1);
        member_if(self.at(quote).is_some() && next_after(self, quote) == Some(':'))
    }

    fn skip_word(&self, mut offset: isize) -> isize {
        while self
            .at(offset)
            .is_some_and(|letter| is_alnum(letter) || matches!(letter, '_' | '-'))
        {
            offset += 1;
        }
        self.scroll(offset)
    }

    fn is_value(&self, draft: &mut Draft, offset: isize) -> bool {
        let start = self.scroll(offset);
        let first = self.at(start);
        if is_quote(first) || first.is_some_and(|letter| "{[-".contains(letter) || is_digit(letter))
        {
            return true;
        }
        let is_literal = ["true", "false", "null"].iter().any(|word| {
            let begin = self.index + start;
            let length = word.len().cast_signed();
            self.slice(begin, begin + length)
                .iter()
                .copied()
                .eq(word.chars())
                && self
                    .at(start + length)
                    .is_none_or(|next| is_space(next) || matches!(next, ',' | '}' | ']'))
        });
        is_literal || {
            let end = draft.look(self, &['"', '\'', '“', '”', '}'], start);
            self.at(end) == Some('}')
        }
    }
}
