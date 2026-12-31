//! DOCTYPE public and system identifier tokenizer states.

use std::collections::VecDeque;

use crate::token::Token;

use super::buf::{TextBuf, is_space, parse_error};
use super::doctype::DoctypeState;
use super::{State, Tokenizer};

impl<'a> Tokenizer<'a> {
    pub(super) fn after_doctype_public_keyword_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        self.after_doctype_keyword(DoctypeState::BeforeDoctypePublicIdentifier, queue)
    }

    pub(super) fn after_doctype_system_keyword_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        self.after_doctype_keyword(DoctypeState::BeforeDoctypeSystemIdentifier, queue)
    }

    fn after_doctype_keyword(
        &mut self,
        next: DoctypeState,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) => self.state = State::Doctype(next),
            Some(c @ ('\'' | '"')) => {
                queue.push_back(parse_error("unexpected-char-in-doctype"));
                self.cursor.unget(Some(c));
                self.state = State::Doctype(next);
            }
            None => {
                queue.push_back(parse_error("eof-in-doctype"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            Some(c) => {
                self.cursor.unget(Some(c));
                self.state = State::Doctype(next);
            }
        }
        true
    }

    pub(super) fn before_doctype_public_identifier_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        self.before_doctype_id(false, "unexpected-end-of-doctype", queue)
    }

    pub(super) fn before_doctype_system_identifier_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        self.before_doctype_id(true, "unexpected-char-in-doctype", queue)
    }

    fn before_doctype_id(
        &mut self,
        system: bool,
        gt_err: &'static str,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) => {}
            Some('"') => self.start_doctype_id(system, true),
            Some('\'') => self.start_doctype_id(system, false),
            Some('>') => {
                queue.push_back(parse_error(gt_err));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            None => {
                queue.push_back(parse_error("eof-in-doctype"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            Some(_) => {
                queue.push_back(parse_error("unexpected-char-in-doctype"));
                self.doctype.correct = false;
                self.state = State::Doctype(DoctypeState::BogusDoctype);
            }
        }
        true
    }

    fn start_doctype_id(&mut self, system: bool, double: bool) {
        if system {
            self.doctype.system_id = Some(TextBuf::Empty);
            self.state = State::Doctype(if double {
                DoctypeState::DoctypeSystemIdentifierDoubleQuoted
            } else {
                DoctypeState::DoctypeSystemIdentifierSingleQuoted
            });
        } else {
            self.doctype.public_id = Some(TextBuf::Empty);
            self.state = State::Doctype(if double {
                DoctypeState::DoctypePublicIdentifierDoubleQuoted
            } else {
                DoctypeState::DoctypePublicIdentifierSingleQuoted
            });
        }
    }

    pub(super) fn doctype_public_identifier_double_quoted_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        self.doctype_quoted_id(
            false,
            '"',
            DoctypeState::AfterDoctypePublicIdentifier,
            queue,
        )
    }

    pub(super) fn doctype_public_identifier_single_quoted_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        self.doctype_quoted_id(
            false,
            '\'',
            DoctypeState::AfterDoctypePublicIdentifier,
            queue,
        )
    }

    pub(super) fn doctype_system_identifier_double_quoted_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        self.doctype_quoted_id(true, '"', DoctypeState::AfterDoctypeSystemIdentifier, queue)
    }

    pub(super) fn doctype_system_identifier_single_quoted_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        self.doctype_quoted_id(
            true,
            '\'',
            DoctypeState::AfterDoctypeSystemIdentifier,
            queue,
        )
    }

    fn doctype_quoted_id(
        &mut self,
        system: bool,
        quote: char,
        after: DoctypeState,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some(c) if c == quote => self.state = State::Doctype(after),
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                let slot = if system {
                    &mut self.doctype.system_id
                } else {
                    &mut self.doctype.public_id
                };
                if let Some(buf) = slot {
                    buf.push_char(text, '\u{FFFD}');
                }
            }
            Some('>') => {
                queue.push_back(parse_error("unexpected-end-of-doctype"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            None => {
                queue.push_back(parse_error("eof-in-doctype"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            Some(c) => {
                let end = self.cursor.pos();
                let slot = if system {
                    &mut self.doctype.system_id
                } else {
                    &mut self.doctype.public_id
                };
                if let Some(buf) = slot {
                    buf.push_range(text, end.saturating_sub(c.len_utf8()), end);
                }
            }
        }
        true
    }

    pub(super) fn after_doctype_public_identifier_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) => {
                self.state = State::Doctype(DoctypeState::BetweenDoctypePublicAndSystemIdentifiers);
            }
            Some('>') => self.emit_doctype(queue),
            Some('"') => {
                queue.push_back(parse_error("unexpected-char-in-doctype"));
                self.start_doctype_id(true, true);
            }
            Some('\'') => {
                queue.push_back(parse_error("unexpected-char-in-doctype"));
                self.start_doctype_id(true, false);
            }
            None => {
                queue.push_back(parse_error("eof-in-doctype"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            Some(_) => {
                queue.push_back(parse_error("unexpected-char-in-doctype"));
                self.doctype.correct = false;
                self.state = State::Doctype(DoctypeState::BogusDoctype);
            }
        }
        true
    }

    pub(super) fn between_doctype_public_and_system_identifiers_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) => {}
            Some('>') => self.emit_doctype(queue),
            Some('"') => self.start_doctype_id(true, true),
            Some('\'') => self.start_doctype_id(true, false),
            None => {
                queue.push_back(parse_error("eof-in-doctype"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            Some(_) => {
                queue.push_back(parse_error("unexpected-char-in-doctype"));
                self.doctype.correct = false;
                self.state = State::Doctype(DoctypeState::BogusDoctype);
            }
        }
        true
    }

    pub(super) fn after_doctype_system_identifier_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) => {}
            Some('>') => self.emit_doctype(queue),
            None => {
                queue.push_back(parse_error("eof-in-doctype"));
                self.doctype.correct = false;
                self.emit_doctype(queue);
            }
            Some(_) => {
                queue.push_back(parse_error("unexpected-char-in-doctype"));
                self.state = State::Doctype(DoctypeState::BogusDoctype);
            }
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

    use super::super::buf::parse_error;
    use super::super::tokenize_all;

    #[test]
    fn flags_missing_space_before_system_id() {
        let input = Input::new(&["<!DOCTYPE html PUBLIC 'p''s'>"]);
        let entities = Entities::from_pairs(&[], &[]);
        let tokens = tokenize_all(&input, &entities);
        assert_eq!(
            tokens,
            vec![
                parse_error("unexpected-char-in-doctype"),
                Token::Doctype(Doctype {
                    name: Cow::Borrowed("html"),
                    public_id: Some(Cow::Borrowed("p")),
                    system_id: Some(Cow::Borrowed("s")),
                    correct: true,
                }),
            ]
        );
    }
}
