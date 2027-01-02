//! DOCTYPE header, name, keyword, and bogus states.

use std::borrow::Cow;
use std::collections::VecDeque;

use crate::stop::{Found, Stop};
use crate::token::Token;

use super::buf::{TextBuf, is_space, parse_error, parse_error_data};
use super::data::DataState;
use super::{State, Tokenizer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DoctypeState {
    Doctype,
    BeforeDoctypeName,
    DoctypeName,
    AfterDoctypeName,
    AfterDoctypePublicKeyword,
    BeforeDoctypePublicIdentifier,
    DoctypePublicIdentifierDoubleQuoted,
    DoctypePublicIdentifierSingleQuoted,
    AfterDoctypePublicIdentifier,
    BetweenDoctypePublicAndSystemIdentifiers,
    AfterDoctypeSystemKeyword,
    BeforeDoctypeSystemIdentifier,
    DoctypeSystemIdentifierDoubleQuoted,
    DoctypeSystemIdentifierSingleQuoted,
    AfterDoctypeSystemIdentifier,
    BogusDoctype,
}

impl<'a> Tokenizer<'a> {
    pub(super) fn dispatch_doctype(
        &mut self,
        state: DoctypeState,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<bool> {
        match state {
            DoctypeState::Doctype => Ok(self.doctype_state(queue)),
            DoctypeState::BeforeDoctypeName => Ok(self.before_doctype_name_state(queue)),
            DoctypeState::DoctypeName => Ok(self.doctype_name_state(queue)),
            DoctypeState::AfterDoctypeName => self.after_doctype_name_state(queue),
            DoctypeState::AfterDoctypePublicKeyword => {
                Ok(self.after_doctype_public_keyword_state(queue))
            }
            DoctypeState::BeforeDoctypePublicIdentifier => {
                Ok(self.before_doctype_public_identifier_state(queue))
            }
            DoctypeState::DoctypePublicIdentifierDoubleQuoted => {
                Ok(self.doctype_public_identifier_double_quoted_state(queue))
            }
            DoctypeState::DoctypePublicIdentifierSingleQuoted => {
                Ok(self.doctype_public_identifier_single_quoted_state(queue))
            }
            DoctypeState::AfterDoctypePublicIdentifier => {
                Ok(self.after_doctype_public_identifier_state(queue))
            }
            DoctypeState::BetweenDoctypePublicAndSystemIdentifiers => {
                Ok(self.between_doctype_public_and_system_identifiers_state(queue))
            }
            DoctypeState::AfterDoctypeSystemKeyword => {
                Ok(self.after_doctype_system_keyword_state(queue))
            }
            DoctypeState::BeforeDoctypeSystemIdentifier => {
                Ok(self.before_doctype_system_identifier_state(queue))
            }
            DoctypeState::DoctypeSystemIdentifierDoubleQuoted => {
                Ok(self.doctype_system_identifier_double_quoted_state(queue))
            }
            DoctypeState::DoctypeSystemIdentifierSingleQuoted => {
                Ok(self.doctype_system_identifier_single_quoted_state(queue))
            }
            DoctypeState::AfterDoctypeSystemIdentifier => {
                Ok(self.after_doctype_system_identifier_state(queue))
            }
            DoctypeState::BogusDoctype => Ok(self.bogus_doctype_state(queue)),
        }
    }

    pub(super) fn emit_doctype(&mut self, queue: &mut VecDeque<Token<'a>>) {
        let doctype = self.doctype.take(self.cursor.text());
        self.last_token_name = Some(doctype.name.clone());
        queue.push_back(Token::Doctype(doctype));
        self.state = State::Data(DataState::Data);
    }

    fn doctype_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) => self.state = State::Doctype(DoctypeState::BeforeDoctypeName),
            None => {
                queue.push_back(parse_error("expected-doctype-name-but-got-eof"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            Some(c) => {
                queue.push_back(parse_error("need-space-after-doctype"));
                self.cursor.unget(Some(c));
                self.state = State::Doctype(DoctypeState::BeforeDoctypeName);
            }
        }
        true
    }

    fn before_doctype_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) => {}
            Some('>') => {
                queue.push_back(parse_error("expected-doctype-name-but-got-right-bracket"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.doctype.name = TextBuf::Owned("\u{FFFD}".to_owned());
                self.state = State::Doctype(DoctypeState::DoctypeName);
            }
            None => {
                queue.push_back(parse_error("expected-doctype-name-but-got-eof"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            Some(c) => {
                let end = self.cursor.pos();
                self.doctype.name = TextBuf::Slice(end.saturating_sub(c.len_utf8()), end);
                self.state = State::Doctype(DoctypeState::DoctypeName);
            }
        }
        true
    }

    fn doctype_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some(c) if is_space(c) => {
                self.doctype.name.make_lower_ascii(text);
                self.state = State::Doctype(DoctypeState::AfterDoctypeName);
            }
            Some('>') => {
                self.doctype.name.make_lower_ascii(text);
                self.emit_doctype(queue);
            }
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.doctype.name.push_char(text, '\u{FFFD}');
            }
            None => {
                queue.push_back(parse_error("eof-in-doctype-name"));
                self.doctype.correct = false;
                self.doctype.name.make_lower_ascii(text);
                self.emit_doctype(queue);
            }
            Some(c) => {
                let end = self.cursor.pos();
                self.doctype
                    .name
                    .push_range(text, end.saturating_sub(c.len_utf8()), end);
            }
        }
        true
    }

    fn after_doctype_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> Found<bool> {
        let mut data = self.cursor.char();
        match data {
            Some(c) if is_space(c) => return Ok(true),
            Some('>') => {
                self.emit_doctype(queue);
                return Ok(true);
            }
            None => {
                self.doctype.correct = false;
                queue.push_back(parse_error("eof-in-doctype"));
                self.emit_doctype(queue);
                return Ok(true);
            }
            Some('p' | 'P') => {
                if self.match_doctype_keyword(b"ublic", &mut data) {
                    self.state = State::Doctype(DoctypeState::AfterDoctypePublicKeyword);
                    return Ok(true);
                }
            }
            Some('s' | 'S') => {
                if self.match_doctype_keyword(b"ystem", &mut data) {
                    self.state = State::Doctype(DoctypeState::AfterDoctypeSystemKeyword);
                    return Ok(true);
                }
            }
            Some(_) => {}
        }
        let Some(bad) = data else {
            return Err(Stop::NotMine);
        };
        let start = self.cursor.pos().saturating_sub(bad.len_utf8());
        let slice = self.cursor.slice_from(start);
        self.cursor.unget(Some(bad));
        queue.push_back(parse_error_data(
            "expected-space-or-right-bracket-in-doctype",
            Cow::Borrowed(slice),
        ));
        self.doctype.correct = false;
        self.state = State::Doctype(DoctypeState::BogusDoctype);
        Ok(true)
    }

    fn match_doctype_keyword(&mut self, rest: &[u8], last: &mut Option<char>) -> bool {
        for &byte in rest {
            *last = self.cursor.char();
            if !last.is_some_and(|c| c.is_ascii() && (c as u8).eq_ignore_ascii_case(&byte)) {
                return false;
            }
        }
        true
    }

    fn bogus_doctype_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some('>') | None => self.emit_doctype(queue),
            Some(_) => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use crate::entities::Entities;
    use crate::input::Input;
    use crate::token::{Doctype, Token};

    use super::super::tokenize_all;

    #[test]
    fn parses_public_and_system_doctype() {
        let input = Input::new(&["<!DOCTYPE HTML PUBLIC \"-//W3C//DTD\" 'sys'>"]);
        let entities = Entities::from_pairs(&[], &[]);
        let tokens = tokenize_all(&input, &entities);
        assert_eq!(
            tokens,
            vec![Token::Doctype(Doctype {
                name: Cow::Borrowed("html"),
                public_id: Some(Cow::Borrowed("-//W3C//DTD")),
                system_id: Some(Cow::Borrowed("sys")),
                correct: true,
            })]
        );
    }
}
