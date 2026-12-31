//! Escaped and double-escaped script data tokenizer states.

use std::borrow::Cow;
use std::collections::VecDeque;

use crate::stop::Found;
use crate::token::Token;

use super::buf::{is_space, parse_error};
use super::data::DataState;
use super::{State, Tokenizer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ScriptState {
    EscapeStart,
    EscapeStartDash,
    Escaped,
    EscapedDash,
    EscapedDashDash,
    EscapedLessThanSign,
    EscapedEndTagOpen,
    EscapedEndTagName,
    DoubleEscapeStart,
    DoubleEscaped,
    DoubleEscapedDash,
    DoubleEscapedDashDash,
    DoubleEscapedLessThanSign,
    DoubleEscapeEnd,
}

impl<'a> Tokenizer<'a> {
    pub(super) fn dispatch_script(
        &mut self,
        state: ScriptState,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<bool> {
        let keep = match state {
            ScriptState::EscapeStart => self.script_data_escape_start_state(queue),
            ScriptState::EscapeStartDash => self.script_data_escape_start_dash_state(queue),
            ScriptState::Escaped => self.script_data_escaped_state(queue),
            ScriptState::EscapedDash => self.script_data_escaped_dash_state(queue),
            ScriptState::EscapedDashDash => self.script_data_escaped_dash_dash_state(queue),
            ScriptState::EscapedLessThanSign => {
                self.script_data_escaped_less_than_sign_state(queue)
            }
            ScriptState::EscapedEndTagOpen => self.script_data_escaped_end_tag_open_state(queue),
            ScriptState::EscapedEndTagName => self.script_data_escaped_end_tag_name_state(queue),
            ScriptState::DoubleEscapeStart => self.script_data_double_escape_start_state(queue),
            ScriptState::DoubleEscaped => self.script_data_double_escaped_state(queue),
            ScriptState::DoubleEscapedDash => self.script_data_double_escaped_dash_state(queue),
            ScriptState::DoubleEscapedDashDash => {
                self.script_data_double_escaped_dash_dash_state(queue)
            }
            ScriptState::DoubleEscapedLessThanSign => {
                self.script_data_double_escaped_less_than_sign_state(queue)
            }
            ScriptState::DoubleEscapeEnd => self.script_data_double_escape_end_state(queue),
        };
        Ok(keep)
    }

    fn emit_char_slice(&self, ch: char, queue: &mut VecDeque<Token<'a>>) {
        let start = self.cursor.pos().saturating_sub(ch.len_utf8());
        queue.push_back(Token::Characters(Cow::Borrowed(
            self.cursor.slice_from(start),
        )));
    }

    fn script_data_escape_start_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.escape_dash_start(State::Script(ScriptState::EscapeStartDash), queue)
    }

    fn script_data_escape_start_dash_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.escape_dash_start(State::Script(ScriptState::EscapedDashDash), queue)
    }

    fn escape_dash_start(&mut self, on_dash: State, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some('-') => {
                queue.push_back(Token::Characters(Cow::Borrowed("-")));
                self.state = on_dash;
            }
            other => {
                self.cursor.unget(other);
                self.state = State::Data(DataState::ScriptData);
            }
        }
        true
    }

    fn script_data_escaped_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some('-') => {
                queue.push_back(Token::Characters(Cow::Borrowed("-")));
                self.state = State::Script(ScriptState::EscapedDash);
            }
            Some('<') => self.state = State::Script(ScriptState::EscapedLessThanSign),
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                queue.push_back(Token::Characters(Cow::Borrowed("\u{FFFD}")));
            }
            None => self.state = State::Data(DataState::Data),
            Some(c) => {
                let start = self.cursor.pos().saturating_sub(c.len_utf8());
                self.cursor.chars_until_3(b'<', b'-', 0);
                queue.push_back(Token::Characters(Cow::Borrowed(
                    self.cursor.slice_from(start),
                )));
            }
        }
        true
    }

    fn script_data_escaped_dash_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.script_dash_step(false, false, queue)
    }

    fn script_data_escaped_dash_dash_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.script_dash_step(false, true, queue)
    }

    fn script_data_escaped_less_than_sign_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some('/') => {
                self.temporary_buffer.clear();
                self.state = State::Script(ScriptState::EscapedEndTagOpen);
            }
            Some(c) if c.is_ascii_alphabetic() => {
                queue.push_back(Token::Characters(Cow::Owned(format!("<{c}"))));
                self.temporary_buffer.clear();
                self.temporary_buffer.push(c);
                self.state = State::Script(ScriptState::DoubleEscapeStart);
            }
            other => {
                queue.push_back(Token::Characters(Cow::Borrowed("<")));
                self.cursor.unget(other);
                self.state = State::Script(ScriptState::Escaped);
            }
        }
        true
    }

    fn script_data_escaped_end_tag_open_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some(c) if c.is_ascii_alphabetic() => {
                self.temporary_buffer.clear();
                self.temporary_buffer.push(c);
                self.state = State::Script(ScriptState::EscapedEndTagName);
            }
            other => {
                queue.push_back(Token::Characters(Cow::Borrowed("</")));
                self.cursor.unget(other);
                self.state = State::Script(ScriptState::Escaped);
            }
        }
        true
    }

    fn script_data_escaped_end_tag_name_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.end_tag_name_state(queue, State::Script(ScriptState::Escaped))
    }

    fn script_data_double_escape_start_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.script_double_escape_boundary(ScriptState::DoubleEscaped, ScriptState::Escaped, queue)
    }

    fn script_data_double_escaped_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        match self.cursor.char() {
            Some('-') => {
                queue.push_back(Token::Characters(Cow::Borrowed("-")));
                self.state = State::Script(ScriptState::DoubleEscapedDash);
            }
            Some('<') => {
                queue.push_back(Token::Characters(Cow::Borrowed("<")));
                self.state = State::Script(ScriptState::DoubleEscapedLessThanSign);
            }
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                queue.push_back(Token::Characters(Cow::Borrowed("\u{FFFD}")));
            }
            None => {
                queue.push_back(parse_error("eof-in-script-in-script"));
                self.state = State::Data(DataState::Data);
            }
            Some(c) => self.emit_char_slice(c, queue),
        }
        true
    }

    fn script_data_double_escaped_dash_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.script_dash_step(true, false, queue)
    }

    fn script_data_double_escaped_dash_dash_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        self.script_dash_step(true, true, queue)
    }

    fn script_data_double_escaped_less_than_sign_state(
        &mut self,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some('/') => {
                queue.push_back(Token::Characters(Cow::Borrowed("/")));
                self.temporary_buffer.clear();
                self.state = State::Script(ScriptState::DoubleEscapeEnd);
            }
            other => {
                self.cursor.unget(other);
                self.state = State::Script(ScriptState::DoubleEscaped);
            }
        }
        true
    }

    fn script_data_double_escape_end_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.script_double_escape_boundary(ScriptState::Escaped, ScriptState::DoubleEscaped, queue)
    }

    fn script_dash_step(
        &mut self,
        double: bool,
        two: bool,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        let base = if double {
            ScriptState::DoubleEscaped
        } else {
            ScriptState::Escaped
        };
        match self.cursor.char() {
            Some('-') => {
                queue.push_back(Token::Characters(Cow::Borrowed("-")));
                self.state = State::Script(if double {
                    ScriptState::DoubleEscapedDashDash
                } else {
                    ScriptState::EscapedDashDash
                });
            }
            Some('<') => {
                if double {
                    queue.push_back(Token::Characters(Cow::Borrowed("<")));
                    self.state = State::Script(ScriptState::DoubleEscapedLessThanSign);
                } else {
                    self.state = State::Script(ScriptState::EscapedLessThanSign);
                }
            }
            Some('>') if two => {
                queue.push_back(Token::Characters(Cow::Borrowed(">")));
                self.state = State::Data(DataState::ScriptData);
            }
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                queue.push_back(Token::Characters(Cow::Borrowed("\u{FFFD}")));
                self.state = State::Script(base);
            }
            None => {
                if double {
                    queue.push_back(parse_error("eof-in-script-in-script"));
                }
                self.state = State::Data(DataState::Data);
            }
            Some(c) => {
                self.emit_char_slice(c, queue);
                self.state = State::Script(base);
            }
        }
        true
    }

    fn script_double_escape_boundary(
        &mut self,
        on_script: ScriptState,
        fallback: ScriptState,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        match self.cursor.char() {
            Some(c) if is_space(c) || matches!(c, '/' | '>') => {
                self.emit_char_slice(c, queue);
                let next = if self.temporary_buffer.eq_ignore_ascii_case("script") {
                    on_script
                } else {
                    fallback
                };
                self.state = State::Script(next);
            }
            Some(c) if c.is_ascii_alphabetic() => {
                self.emit_char_slice(c, queue);
                self.temporary_buffer.push(c);
            }
            other => {
                self.cursor.unget(other);
                self.state = State::Script(fallback);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use crate::entities::Entities;
    use crate::input::Input;
    use crate::token::{Content, Tag, Token};

    use super::super::Tokenizer;

    #[test]
    fn handles_double_escaped_script() {
        let input = Input::new(&["<script><!--<script></script>--></script>"]);
        let entities = Entities::from_pairs(&[], &[]);
        let mut tok = Tokenizer::new(&input, &entities);
        let mut queue = VecDeque::new();
        let mut text = String::new();
        let mut ended = false;
        while let Ok(true) = tok.step(false, &mut queue) {
            while let Some(token) = queue.pop_front() {
                match token {
                    Token::Start(Tag { ref name, .. }) if name == "script" => {
                        tok.set_content(Content::Script)
                    }
                    Token::Characters(s) => text.push_str(&s),
                    Token::End(Tag { ref name, .. }) if name == "script" => ended = true,
                    _ => {}
                }
            }
        }
        assert!(ended);
        assert_eq!(text, "<!--<script></script>-->");
    }
}
