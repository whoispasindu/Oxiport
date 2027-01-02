//! Attribute name and value tokenizer states.

use std::collections::VecDeque;

use crate::stop::Found;
use crate::token::Token;

use super::buf::{is_space, parse_error};
use super::data::DataState;
use super::tag::TagState;
use super::{State, Tokenizer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AttrState {
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValueDoubleQuoted,
    AttributeValueSingleQuoted,
    AttributeValueUnQuoted,
    AfterAttributeValue,
}

impl<'a> Tokenizer<'a> {
    pub(super) fn dispatch_attr(
        &mut self,
        state: AttrState,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<bool> {
        match state {
            AttrState::BeforeAttributeName => Ok(self.before_attribute_name_state(queue)),
            AttrState::AttributeName => Ok(self.attribute_name_state(queue)),
            AttrState::AfterAttributeName => Ok(self.after_attribute_name_state(queue)),
            AttrState::BeforeAttributeValue => Ok(self.before_attribute_value_state(queue)),
            AttrState::AttributeValueDoubleQuoted => {
                self.attribute_value_double_quoted_state(queue)
            }
            AttrState::AttributeValueSingleQuoted => {
                self.attribute_value_single_quoted_state(queue)
            }
            AttrState::AttributeValueUnQuoted => self.attribute_value_unquoted_state(queue),
            AttrState::AfterAttributeValue => Ok(self.after_attribute_value_state(queue)),
        }
    }

    fn before_attribute_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.start_attr_name_state(
            false,
            "invalid-character-in-attribute-name",
            "expected-attribute-name-but-got-eof",
            queue,
        )
    }

    fn after_attribute_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.start_attr_name_state(
            true,
            "invalid-character-after-attribute-name",
            "expected-end-of-tag-but-got-eof",
            queue,
        )
    }

    fn start_attr_name_state(
        &mut self,
        after: bool,
        bad_err: &'static str,
        eof_err: &'static str,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) => {
                self.cursor.chars_until_not_space();
            }
            Some('=') if after => self.state = State::Attr(AttrState::BeforeAttributeValue),
            Some('>') => self.emit_current_tag(queue),
            Some('/') => self.state = State::Tag(TagState::SelfClosingStartTag),
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.tag.push_attr_owned("\u{FFFD}");
                self.state = State::Attr(AttrState::AttributeName);
            }
            Some('\'' | '"' | '<' | '=') => {
                queue.push_back(parse_error(bad_err));
                self.begin_attr_char(1);
            }
            None => {
                queue.push_back(parse_error(eof_err));
                self.state = State::Data(DataState::Data);
            }
            Some(c) => self.begin_attr_char(c.len_utf8()),
        }
        true
    }

    fn begin_attr_char(&mut self, width: usize) {
        let end = self.cursor.pos();
        self.tag.push_attr_range(end.saturating_sub(width), end);
        self.state = State::Attr(AttrState::AttributeName);
    }

    fn attribute_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let text = self.cursor.text();
        let (mut leaving, mut emit) = (true, false);
        match self.cursor.char() {
            Some('=') => self.state = State::Attr(AttrState::BeforeAttributeValue),
            Some(c) if c.is_ascii_alphabetic() => {
                let start = self.cursor.pos().saturating_sub(c.len_utf8());
                self.cursor.chars_until_not_ascii_alpha();
                self.push_attr_name_range(text, start, self.cursor.pos());
                leaving = false;
            }
            Some('>') => emit = true,
            Some(c) if is_space(c) => self.state = State::Attr(AttrState::AfterAttributeName),
            Some('/') => self.state = State::Tag(TagState::SelfClosingStartTag),
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                if let Some((name, _)) = self.tag.attrs.last_mut() {
                    name.push_char(text, '\u{FFFD}');
                }
                leaving = false;
            }
            Some('\'' | '"' | '<') => {
                queue.push_back(parse_error("invalid-character-in-attribute-name"));
                let end = self.cursor.pos();
                self.push_attr_name_range(text, end.saturating_sub(1), end);
                leaving = false;
            }
            None => {
                queue.push_back(parse_error("eof-in-attribute-name"));
                self.state = State::Data(DataState::Data);
            }
            Some(c) => {
                let end = self.cursor.pos();
                self.push_attr_name_range(text, end.saturating_sub(c.len_utf8()), end);
                leaving = false;
            }
        }
        if leaving {
            if self.tag.finalize_last_attr_name(text) {
                queue.push_back(parse_error("duplicate-attribute"));
            }
            if emit {
                self.emit_current_tag(queue);
            }
        }
        true
    }

    fn before_attribute_value_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some(c) if is_space(c) => {
                self.cursor.chars_until_not_space();
            }
            Some('"') => self.state = State::Attr(AttrState::AttributeValueDoubleQuoted),
            Some('&') => {
                self.state = State::Attr(AttrState::AttributeValueUnQuoted);
                self.cursor.unget(Some('&'));
            }
            Some('\'') => self.state = State::Attr(AttrState::AttributeValueSingleQuoted),
            Some('>') => {
                queue.push_back(parse_error(
                    "expected-attribute-value-but-got-right-bracket",
                ));
                self.emit_current_tag(queue);
            }
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.push_attr_val_char(text, '\u{FFFD}');
                self.state = State::Attr(AttrState::AttributeValueUnQuoted);
            }
            Some('=' | '<' | '`') => {
                queue.push_back(parse_error("equals-in-unquoted-attribute-value"));
                let end = self.cursor.pos();
                self.push_attr_val_range(text, end.saturating_sub(1), end);
                self.state = State::Attr(AttrState::AttributeValueUnQuoted);
            }
            None => {
                queue.push_back(parse_error("expected-attribute-value-but-got-eof"));
                self.state = State::Data(DataState::Data);
            }
            Some(c) => {
                let end = self.cursor.pos();
                self.push_attr_val_range(text, end.saturating_sub(c.len_utf8()), end);
                self.state = State::Attr(AttrState::AttributeValueUnQuoted);
            }
        }
        true
    }

    fn attribute_value_double_quoted_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<bool> {
        self.attribute_value_quoted_state('"', b'"', "eof-in-attribute-value-double-quote", queue)
    }

    fn attribute_value_single_quoted_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<bool> {
        self.attribute_value_quoted_state('\'', b'\'', "eof-in-attribute-value-single-quote", queue)
    }

    fn attribute_value_quoted_state(
        &mut self,
        quote: char,
        quote_byte: u8,
        eof_err: &'static str,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<bool> {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some(c) if c == quote => self.state = State::Attr(AttrState::AfterAttributeValue),
            Some('&') => self.consume_entity(Some(quote), true, queue)?,
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.push_attr_val_char(text, '\u{FFFD}');
            }
            None => {
                queue.push_back(parse_error(eof_err));
                self.state = State::Data(DataState::Data);
            }
            Some(c) => {
                let start = self.cursor.pos().saturating_sub(c.len_utf8());
                self.cursor.chars_until_3(quote_byte, b'&', 0);
                self.push_attr_val_range(text, start, self.cursor.pos());
            }
        }
        Ok(true)
    }

    fn attribute_value_unquoted_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> Found<bool> {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some(c) if is_space(c) => self.state = State::Attr(AttrState::BeforeAttributeName),
            Some('&') => self.consume_entity(Some('>'), true, queue)?,
            Some('>') => self.emit_current_tag(queue),
            Some('"' | '\'' | '=' | '<' | '`') => {
                queue.push_back(parse_error(
                    "unexpected-character-in-unquoted-attribute-value",
                ));
                let end = self.cursor.pos();
                self.push_attr_val_range(text, end.saturating_sub(1), end);
            }
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.push_attr_val_char(text, '\u{FFFD}');
            }
            None => {
                queue.push_back(parse_error("eof-in-attribute-value-no-quotes"));
                self.state = State::Data(DataState::Data);
            }
            Some(c) => {
                let start = self.cursor.pos().saturating_sub(c.len_utf8());
                self.cursor.chars_until_unquoted_stop();
                self.push_attr_val_range(text, start, self.cursor.pos());
            }
        }
        Ok(true)
    }

    fn after_attribute_value_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) => self.state = State::Attr(AttrState::BeforeAttributeName),
            Some('>') => self.emit_current_tag(queue),
            Some('/') => self.state = State::Tag(TagState::SelfClosingStartTag),
            None => {
                queue.push_back(parse_error("unexpected-EOF-after-attribute-value"));
                self.state = State::Data(DataState::Data);
            }
            Some(c) => {
                queue.push_back(parse_error("unexpected-character-after-attribute-value"));
                self.cursor.unget(Some(c));
                self.state = State::Attr(AttrState::BeforeAttributeName);
            }
        }
        true
    }

    fn push_attr_name_range(&mut self, text: &str, start: usize, end: usize) {
        if let Some((name, _)) = self.tag.attrs.last_mut() {
            name.push_range(text, start, end);
        }
    }

    fn push_attr_val_range(&mut self, text: &str, start: usize, end: usize) {
        if let Some((_, val)) = self.tag.attrs.last_mut() {
            val.push_range(text, start, end);
        }
    }

    fn push_attr_val_char(&mut self, text: &str, ch: char) {
        if let Some((_, val)) = self.tag.attrs.last_mut() {
            val.push_char(text, ch);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use crate::entities::Entities;
    use crate::input::Input;
    use crate::token::{Tag, Token};

    use super::super::buf::parse_error;
    use super::super::tokenize_all;

    #[test]
    fn parses_quoted_unquoted_and_duplicate_attributes() {
        let input = Input::new(&["<a X='1&amp;2' y=hi x=\"3\">"]);
        let entities = Entities::from_pairs(&[("amp;", "&")], &[]);
        assert_eq!(
            tokenize_all(&input, &entities),
            vec![
                parse_error("duplicate-attribute"),
                Token::Start(Tag {
                    name: Cow::Borrowed("a"),
                    attributes: vec![
                        (Cow::Borrowed("x"), Cow::Owned("1&2".to_owned())),
                        (Cow::Borrowed("y"), Cow::Borrowed("hi")),
                    ],
                    self_closing: false,
                }),
            ]
        );
    }
}
