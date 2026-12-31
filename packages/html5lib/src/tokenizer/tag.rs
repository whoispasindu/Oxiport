//! Tag open, tag name, self-closing, and tag emission states.

use std::borrow::Cow;
use std::collections::VecDeque;

use crate::stop::Found;
use crate::token::{Tag, Token};

use super::attr::AttrState;
use super::buf::{TextBuf, is_space, parse_error, parse_error_data};
use super::comment::CommentState;
use super::data::DataState;
use super::{State, Tokenizer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TagState {
    TagOpen,
    CloseTagOpen,
    TagName,
    SelfClosingStartTag,
}

impl<'a> Tokenizer<'a> {
    pub(super) fn dispatch_tag(
        &mut self,
        state: TagState,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<bool> {
        let keep = match state {
            TagState::TagOpen => self.tag_open_state(queue),
            TagState::CloseTagOpen => self.close_tag_open_state(queue),
            TagState::TagName => self.tag_name_state(queue),
            TagState::SelfClosingStartTag => self.self_closing_start_tag_state(queue),
        };
        Ok(keep)
    }

    pub(super) fn emit_current_tag(&mut self, queue: &mut VecDeque<Token<'a>>) {
        let text = self.cursor.text();
        let is_end = self.tag.is_end;
        let self_closing = self.tag.self_closing;
        let name = std::mem::take(&mut self.tag.name).into_lower_ascii(text);
        self.last_token_name = Some(name.clone());
        if is_end {
            if !self.tag.attrs.is_empty() {
                queue.push_back(parse_error("attributes-in-end-tag"));
            }
            if self_closing {
                queue.push_back(parse_error("self-closing-flag-on-end-tag"));
            }
            self.tag.clear_attrs();
            queue.push_back(Token::End(Tag {
                name,
                attributes: Vec::new(),
                self_closing,
            }));
        } else {
            let attributes = self.tag.take_start_attrs(text);
            queue.push_back(Token::Start(Tag {
                name,
                attributes,
                self_closing,
            }));
        }
        self.state = State::Data(DataState::Data);
    }

    fn tag_open_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some('!') => self.state = State::Comment(CommentState::MarkupDeclarationOpen),
            Some('/') => self.state = State::Tag(TagState::CloseTagOpen),
            Some(c) if c.is_ascii_alphabetic() => {
                let end = self.cursor.pos();
                self.tag
                    .reset(false, TextBuf::Slice(end.saturating_sub(c.len_utf8()), end));
                self.state = State::Tag(TagState::TagName);
            }
            Some('>') => {
                queue.push_back(parse_error("expected-tag-name-but-got-right-bracket"));
                queue.push_back(Token::Characters(Cow::Borrowed("<>")));
                self.state = State::Data(DataState::Data);
            }
            Some('?') => {
                queue.push_back(parse_error("expected-tag-name-but-got-question-mark"));
                self.cursor.unget(Some('?'));
                self.state = State::Comment(CommentState::BogusComment);
            }
            other => {
                queue.push_back(parse_error("expected-tag-name"));
                queue.push_back(Token::Characters(Cow::Borrowed("<")));
                self.cursor.unget(other);
                self.state = State::Data(DataState::Data);
            }
        }
        true
    }

    fn close_tag_open_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some(c) if c.is_ascii_alphabetic() => {
                let end = self.cursor.pos();
                self.tag
                    .reset(true, TextBuf::Slice(end.saturating_sub(c.len_utf8()), end));
                self.state = State::Tag(TagState::TagName);
            }
            Some('>') => {
                queue.push_back(parse_error("expected-closing-tag-but-got-right-bracket"));
                self.state = State::Data(DataState::Data);
            }
            None => {
                queue.push_back(parse_error("expected-closing-tag-but-got-eof"));
                queue.push_back(Token::Characters(Cow::Borrowed("</")));
                self.state = State::Data(DataState::Data);
            }
            Some(c) => {
                let start = self.cursor.pos().saturating_sub(c.len_utf8());
                let slice = self.cursor.slice_from(start);
                queue.push_back(parse_error_data(
                    "expected-closing-tag-but-got-char",
                    Cow::Borrowed(slice),
                ));
                self.cursor.unget(Some(c));
                self.state = State::Comment(CommentState::BogusComment);
            }
        }
        true
    }

    fn tag_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some(c) if is_space(c) => self.state = State::Attr(AttrState::BeforeAttributeName),
            Some('>') => self.emit_current_tag(queue),
            None => {
                queue.push_back(parse_error("eof-in-tag-name"));
                self.state = State::Data(DataState::Data);
            }
            Some('/') => self.state = State::Tag(TagState::SelfClosingStartTag),
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.tag.name.push_char(text, '\u{FFFD}');
            }
            Some(c) => {
                let end = self.cursor.pos();
                self.tag
                    .name
                    .push_range(text, end.saturating_sub(c.len_utf8()), end);
            }
        }
        true
    }

    fn self_closing_start_tag_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some('>') => {
                self.tag.self_closing = true;
                self.emit_current_tag(queue);
            }
            None => {
                queue.push_back(parse_error("unexpected-EOF-after-solidus-in-tag"));
                self.state = State::Data(DataState::Data);
            }
            Some(c) => {
                queue.push_back(parse_error("unexpected-character-after-solidus-in-tag"));
                self.cursor.unget(Some(c));
                self.state = State::Attr(AttrState::BeforeAttributeName);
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
    use crate::token::{Tag, Token};

    use super::super::buf::parse_error;
    use super::super::tokenize_all;

    #[test]
    fn emits_end_tag_errors_before_token() {
        let input = Input::new(&["</DIV a=1 />"]);
        let entities = Entities::from_pairs(&[], &[]);
        let tokens = tokenize_all(&input, &entities);
        assert_eq!(
            tokens,
            vec![
                parse_error("attributes-in-end-tag"),
                parse_error("self-closing-flag-on-end-tag"),
                Token::End(Tag {
                    name: Cow::Borrowed("div"),
                    attributes: Vec::new(),
                    self_closing: true,
                }),
            ]
        );
    }
}
