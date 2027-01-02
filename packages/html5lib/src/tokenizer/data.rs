//! Data, RCDATA, RAWTEXT, script data, plaintext, and their end-tag states.

use std::borrow::Cow;
use std::collections::VecDeque;

use crate::stop::Found;
use crate::token::Token;

use super::attr::AttrState;
use super::buf::{TextBuf, is_space, parse_error};
use super::script::ScriptState;
use super::tag::TagState;
use super::{State, Tokenizer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DataState {
    Data,
    EntityData,
    Rcdata,
    CharacterReferenceInRcdata,
    Rawtext,
    ScriptData,
    Plaintext,
    RcdataLessThanSign,
    RcdataEndTagOpen,
    RcdataEndTagName,
    RawtextLessThanSign,
    RawtextEndTagOpen,
    RawtextEndTagName,
    ScriptDataLessThanSign,
    ScriptDataEndTagOpen,
    ScriptDataEndTagName,
}

impl<'a> Tokenizer<'a> {
    pub(super) fn dispatch_data(
        &mut self,
        state: DataState,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<bool> {
        match state {
            DataState::Data => Ok(self.data_state(queue)),
            DataState::EntityData => self.entity_data_state(queue),
            DataState::Rcdata => Ok(self.rcdata_state(queue)),
            DataState::CharacterReferenceInRcdata => self.character_reference_in_rcdata(queue),
            DataState::Rawtext => Ok(self.rawtext_state(queue)),
            DataState::ScriptData => Ok(self.script_data_state(queue)),
            DataState::Plaintext => Ok(self.plaintext_state(queue)),
            DataState::RcdataLessThanSign => Ok(self.rcdata_less_than_sign_state(queue)),
            DataState::RcdataEndTagOpen => Ok(self.rcdata_end_tag_open_state(queue)),
            DataState::RcdataEndTagName => Ok(self.rcdata_end_tag_name_state(queue)),
            DataState::RawtextLessThanSign => Ok(self.rawtext_less_than_sign_state(queue)),
            DataState::RawtextEndTagOpen => Ok(self.rawtext_end_tag_open_state(queue)),
            DataState::RawtextEndTagName => Ok(self.rawtext_end_tag_name_state(queue)),
            DataState::ScriptDataLessThanSign => Ok(self.script_data_less_than_sign_state(queue)),
            DataState::ScriptDataEndTagOpen => Ok(self.script_data_end_tag_open_state(queue)),
            DataState::ScriptDataEndTagName => Ok(self.script_data_end_tag_name_state(queue)),
        }
    }

    fn data_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.text_data_state(
            State::Data(DataState::EntityData),
            State::Tag(TagState::TagOpen),
            "\0",
            queue,
        )
    }

    fn entity_data_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> Found<bool> {
        self.consume_entity(None, false, queue)?;
        self.state = State::Data(DataState::Data);
        Ok(true)
    }

    fn rcdata_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.text_data_state(
            State::Data(DataState::CharacterReferenceInRcdata),
            State::Data(DataState::RcdataLessThanSign),
            "\u{FFFD}",
            queue,
        )
    }

    fn text_data_state(
        &mut self,
        amp_state: State,
        lt_state: State,
        null_text: &'static str,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        let Some(data) = self.cursor.char() else {
            return false;
        };
        match data {
            '&' => self.state = amp_state,
            '<' => self.state = lt_state,
            '\0' => {
                queue.push_back(parse_error("invalid-codepoint"));
                queue.push_back(Token::Characters(Cow::Borrowed(null_text)));
            }
            c if is_space(c) => {
                let start = self.cursor.pos().saturating_sub(c.len_utf8());
                self.cursor.chars_until_not_space();
                queue.push_back(Token::Space(Cow::Borrowed(self.cursor.slice_from(start))));
            }
            c => {
                let start = self.cursor.pos().saturating_sub(c.len_utf8());
                self.cursor.chars_until_3(b'&', b'<', 0);
                queue.push_back(Token::Characters(Cow::Borrowed(
                    self.cursor.slice_from(start),
                )));
            }
        }
        true
    }

    fn character_reference_in_rcdata(&mut self, queue: &mut VecDeque<Token<'a>>) -> Found<bool> {
        self.consume_entity(None, false, queue)?;
        self.state = State::Data(DataState::Rcdata);
        Ok(true)
    }

    fn rawtext_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.raw_like_data_state(State::Data(DataState::RawtextLessThanSign), queue)
    }

    fn script_data_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.raw_like_data_state(State::Data(DataState::ScriptDataLessThanSign), queue)
    }

    fn raw_like_data_state(&mut self, lt_state: State, queue: &mut VecDeque<Token<'a>>) -> bool {
        let Some(data) = self.cursor.char() else {
            return false;
        };
        match data {
            '<' => self.state = lt_state,
            '\0' => {
                queue.push_back(parse_error("invalid-codepoint"));
                queue.push_back(Token::Characters(Cow::Borrowed("\u{FFFD}")));
            }
            c => {
                let start = self.cursor.pos().saturating_sub(c.len_utf8());
                self.cursor.chars_until_2(b'<', 0);
                queue.push_back(Token::Characters(Cow::Borrowed(
                    self.cursor.slice_from(start),
                )));
            }
        }
        true
    }

    fn plaintext_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let Some(data) = self.cursor.char() else {
            return false;
        };
        if data == '\0' {
            queue.push_back(parse_error("invalid-codepoint"));
            queue.push_back(Token::Characters(Cow::Borrowed("\u{FFFD}")));
        } else {
            let start = self.cursor.pos().saturating_sub(data.len_utf8());
            self.cursor.chars_until_1(0);
            queue.push_back(Token::Characters(Cow::Borrowed(
                self.cursor.slice_from(start),
            )));
        }
        true
    }

    fn rcdata_less_than_sign_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.less_than_state(
            State::Data(DataState::RcdataEndTagOpen),
            State::Data(DataState::Rcdata),
            queue,
        )
    }

    fn rcdata_end_tag_open_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.end_tag_open_state(
            State::Data(DataState::RcdataEndTagName),
            State::Data(DataState::Rcdata),
            queue,
        )
    }

    fn rcdata_end_tag_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.end_tag_name_state(queue, State::Data(DataState::Rcdata))
    }

    fn rawtext_less_than_sign_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.less_than_state(
            State::Data(DataState::RawtextEndTagOpen),
            State::Data(DataState::Rawtext),
            queue,
        )
    }

    fn rawtext_end_tag_open_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.end_tag_open_state(
            State::Data(DataState::RawtextEndTagName),
            State::Data(DataState::Rawtext),
            queue,
        )
    }

    fn rawtext_end_tag_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.end_tag_name_state(queue, State::Data(DataState::Rawtext))
    }

    fn script_data_less_than_sign_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some('/') => {
                self.temporary_buffer.clear();
                self.state = State::Data(DataState::ScriptDataEndTagOpen);
            }
            Some('!') => {
                queue.push_back(Token::Characters(Cow::Borrowed("<!")));
                self.state = State::Script(ScriptState::EscapeStart);
            }
            other => {
                queue.push_back(Token::Characters(Cow::Borrowed("<")));
                self.cursor.unget(other);
                self.state = State::Data(DataState::ScriptData);
            }
        }
        true
    }

    fn script_data_end_tag_open_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.end_tag_open_state(
            State::Data(DataState::ScriptDataEndTagName),
            State::Data(DataState::ScriptData),
            queue,
        )
    }

    fn script_data_end_tag_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.end_tag_name_state(queue, State::Data(DataState::ScriptData))
    }

    fn less_than_state(
        &mut self,
        on_slash: State,
        fallback: State,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some('/') => {
                self.temporary_buffer.clear();
                self.state = on_slash;
            }
            other => {
                queue.push_back(Token::Characters(Cow::Borrowed("<")));
                self.cursor.unget(other);
                self.state = fallback;
            }
        }
        true
    }

    fn end_tag_open_state(
        &mut self,
        on_alpha: State,
        fallback: State,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some(c) if c.is_ascii_alphabetic() => {
                self.temporary_buffer.push(c);
                self.state = on_alpha;
            }
            other => {
                queue.push_back(Token::Characters(Cow::Borrowed("</")));
                self.cursor.unget(other);
                self.state = fallback;
            }
        }
        true
    }

    pub(super) fn end_tag_name_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
        fallback: State,
    ) -> bool {
        let appropriate = self.is_appropriate_end_tag();
        match self.cursor.char() {
            Some(c) if appropriate && is_space(c) => {
                self.tag
                    .reset(true, TextBuf::Owned(self.temporary_buffer.clone()));
                self.state = State::Attr(AttrState::BeforeAttributeName);
            }
            Some('/') if appropriate => {
                self.tag
                    .reset(true, TextBuf::Owned(self.temporary_buffer.clone()));
                self.state = State::Tag(TagState::SelfClosingStartTag);
            }
            Some('>') if appropriate => {
                self.tag
                    .reset(true, TextBuf::Owned(self.temporary_buffer.clone()));
                self.emit_current_tag(queue);
            }
            Some(c) if c.is_ascii_alphabetic() => self.temporary_buffer.push(c),
            other => {
                let mut text = String::with_capacity(self.temporary_buffer.len().saturating_add(2));
                text.push_str("</");
                text.push_str(&self.temporary_buffer);
                queue.push_back(Token::Characters(Cow::Owned(text)));
                self.cursor.unget(other);
                self.state = fallback;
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
    use crate::token::Token;

    use super::super::buf::parse_error;
    use super::super::tokenize_all;

    #[test]
    fn splits_spaces_nulls_and_characters() {
        let input = Input::new(&["  a b\0c"]);
        let entities = Entities::from_pairs(&[], &[]);
        assert_eq!(
            tokenize_all(&input, &entities),
            vec![
                Token::Space(Cow::Borrowed("  ")),
                Token::Characters(Cow::Borrowed("a b")),
                parse_error("invalid-codepoint"),
                Token::Characters(Cow::Borrowed("\0")),
                Token::Characters(Cow::Borrowed("c")),
            ]
        );
    }
}
