//! Markup declaration, bogus comment, comment, and CDATA tokenizer states.

use std::borrow::Cow;
use std::collections::VecDeque;

use crate::stop::Found;
use crate::token::Token;

use super::buf::{TextBuf, parse_error};
use super::data::DataState;
use super::doctype::DoctypeState;
use super::{State, Tokenizer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CommentState {
    BogusComment,
    MarkupDeclarationOpen,
    CommentStart,
    CommentStartDash,
    Comment,
    CommentEndDash,
    CommentEnd,
    CommentEndBang,
    CdataSection,
}

impl<'a> Tokenizer<'a> {
    pub(super) fn dispatch_comment(
        &mut self,
        state: CommentState,
        foreign: bool,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<bool> {
        match state {
            CommentState::BogusComment => Ok(self.bogus_comment_state(queue)),
            CommentState::MarkupDeclarationOpen => {
                Ok(self.markup_declaration_open_state(foreign, queue))
            }
            CommentState::CommentStart => Ok(self.comment_start_state(queue)),
            CommentState::CommentStartDash => Ok(self.comment_start_dash_state(queue)),
            CommentState::Comment => Ok(self.comment_state(queue)),
            CommentState::CommentEndDash => Ok(self.comment_end_dash_state(queue)),
            CommentState::CommentEnd => Ok(self.comment_end_state(queue)),
            CommentState::CommentEndBang => Ok(self.comment_end_bang_state(queue)),
            CommentState::CdataSection => self.cdata_section_state(queue),
        }
    }

    fn emit_comment(&mut self, queue: &mut VecDeque<Token<'a>>) {
        let data = std::mem::take(&mut self.comment).into_text(self.cursor.text());
        queue.push_back(Token::Comment(data));
        self.state = State::Data(DataState::Data);
    }

    fn fail_comment(&mut self, code: &'static str, queue: &mut VecDeque<Token<'a>>) {
        queue.push_back(parse_error(code));
        self.emit_comment(queue);
    }

    fn bogus_comment_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let data = self.cursor.chars_until_1(b'>');
        let text = if memchr::memchr(0, data.as_bytes()).is_some() {
            Cow::Owned(data.replace('\0', "\u{FFFD}"))
        } else {
            Cow::Borrowed(data)
        };
        queue.push_back(Token::Comment(text));
        self.cursor.char();
        self.state = State::Data(DataState::Data);
        true
    }

    fn markup_declaration_open_state(
        &mut self,
        foreign: bool,
        queue: &mut VecDeque<Token<'a>>,
    ) -> bool {
        let mut stack = [None; 7];
        let mut len = 1;
        let first = self.cursor.char();
        if let Some(slot) = stack.first_mut() {
            *slot = first;
        }
        if first == Some('-') {
            let second = self.cursor.char();
            if let Some(slot) = stack.get_mut(1) {
                *slot = second;
            }
            len = 2;
            if second == Some('-') {
                self.comment = TextBuf::Empty;
                self.last_token_name = None;
                self.state = State::Comment(CommentState::CommentStart);
                return true;
            }
        } else if matches!(first, Some('d' | 'D')) {
            if self.match_bytes(b"octype", true, &mut stack, &mut len) {
                self.doctype.reset();
                self.state = State::Doctype(DoctypeState::Doctype);
                return true;
            }
        } else if first == Some('[')
            && foreign
            && self.match_bytes(b"CDATA[", false, &mut stack, &mut len)
        {
            self.state = State::Comment(CommentState::CdataSection);
            return true;
        }
        queue.push_back(parse_error("expected-dashes-or-doctype"));
        for &ch in stack.get(..len).unwrap_or(&[]).iter().rev() {
            self.cursor.unget(ch);
        }
        self.state = State::Comment(CommentState::BogusComment);
        true
    }

    fn match_bytes(
        &mut self,
        expected: &[u8],
        icase: bool,
        stack: &mut [Option<char>; 7],
        len: &mut usize,
    ) -> bool {
        for &byte in expected {
            let ch = self.cursor.char();
            if let Some(slot) = stack.get_mut(*len) {
                *slot = ch;
            }
            *len = len.saturating_add(1);
            let ok = if icase {
                ch.is_some_and(|c| c.is_ascii() && (c as u8).eq_ignore_ascii_case(&byte))
            } else {
                ch == Some(byte as char)
            };
            if !ok {
                return false;
            }
        }
        true
    }

    fn comment_start_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some('-') => self.state = State::Comment(CommentState::CommentStartDash),
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.comment.push_char(text, '\u{FFFD}');
            }
            Some('>') => self.fail_comment("incorrect-comment", queue),
            None => self.fail_comment("eof-in-comment", queue),
            Some(c) => {
                let end = self.cursor.pos();
                self.comment
                    .push_range(text, end.saturating_sub(c.len_utf8()), end);
                self.state = State::Comment(CommentState::Comment);
            }
        }
        true
    }

    fn comment_start_dash_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.comment_dash_state(true, queue)
    }

    fn comment_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some('-') => self.state = State::Comment(CommentState::CommentEndDash),
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.comment.push_char(text, '\u{FFFD}');
            }
            None => self.fail_comment("eof-in-comment", queue),
            Some(c) => {
                let start = self.cursor.pos().saturating_sub(c.len_utf8());
                self.cursor.chars_until_2(b'-', 0);
                self.comment.push_range(text, start, self.cursor.pos());
            }
        }
        true
    }

    fn comment_end_dash_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        self.comment_dash_state(false, queue)
    }

    fn comment_dash_state(&mut self, start: bool, queue: &mut VecDeque<Token<'a>>) -> bool {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some('-') => self.state = State::Comment(CommentState::CommentEnd),
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.comment.push_str(text, "-\u{FFFD}");
                if !start {
                    self.state = State::Comment(CommentState::Comment);
                }
            }
            Some('>') if start => self.fail_comment("incorrect-comment", queue),
            None => self.fail_comment(
                if start {
                    "eof-in-comment"
                } else {
                    "eof-in-comment-end-dash"
                },
                queue,
            ),
            Some(c) => {
                self.comment.push_char(text, '-');
                self.comment.push_char(text, c);
                self.state = State::Comment(CommentState::Comment);
            }
        }
        true
    }

    fn comment_end_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some('>') => self.emit_comment(queue),
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.comment.push_str(text, "--\u{FFFD}");
                self.state = State::Comment(CommentState::Comment);
            }
            Some('!') => {
                queue.push_back(parse_error("unexpected-bang-after-double-dash-in-comment"));
                self.state = State::Comment(CommentState::CommentEndBang);
            }
            Some('-') => {
                queue.push_back(parse_error("unexpected-dash-after-double-dash-in-comment"));
                self.comment.push_char(text, '-');
            }
            None => self.fail_comment("eof-in-comment-double-dash", queue),
            Some(c) => {
                queue.push_back(parse_error("unexpected-char-in-comment"));
                self.comment.push_str(text, "--");
                self.comment.push_char(text, c);
                self.state = State::Comment(CommentState::Comment);
            }
        }
        true
    }

    fn comment_end_bang_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> bool {
        let text = self.cursor.text();
        match self.cursor.char() {
            Some('>') => self.emit_comment(queue),
            Some('-') => {
                self.comment.push_str(text, "--!");
                self.state = State::Comment(CommentState::CommentEndDash);
            }
            Some('\0') => {
                queue.push_back(parse_error("invalid-codepoint"));
                self.comment.push_str(text, "--!\u{FFFD}");
                self.state = State::Comment(CommentState::Comment);
            }
            None => self.fail_comment("eof-in-comment-end-bang-state", queue),
            Some(c) => {
                self.comment.push_str(text, "--!");
                self.comment.push_char(text, c);
                self.state = State::Comment(CommentState::Comment);
            }
        }
        true
    }

    fn cdata_section_state(&mut self, queue: &mut VecDeque<Token<'a>>) -> Found<bool> {
        let start = self.cursor.pos();
        let end = loop {
            self.watch.step()?;
            self.cursor.chars_until_1(b']');
            let tail = self.cursor.chars_until_1(b'>');
            match self.cursor.char() {
                None => break self.cursor.pos(),
                Some(_) if tail.ends_with("]]") => break self.cursor.pos().saturating_sub(3),
                Some(_) => {}
            }
        };
        let raw = self.cursor.text().get(start..end).unwrap_or("");
        let data = if memchr::memchr(0, raw.as_bytes()).is_some() {
            for _ in memchr::memchr_iter(0, raw.as_bytes()) {
                queue.push_back(parse_error("invalid-codepoint"));
            }
            Cow::Owned(raw.replace('\0', "\u{FFFD}"))
        } else {
            Cow::Borrowed(raw)
        };
        if !data.is_empty() {
            queue.push_back(Token::Characters(data));
        }
        self.state = State::Data(DataState::Data);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::collections::VecDeque;

    use crate::entities::Entities;
    use crate::input::Input;
    use crate::token::Token;

    use super::super::Tokenizer;

    #[test]
    fn tokenizes_comment_and_foreign_cdata() {
        let input = Input::new(&["<!-- hi --><![CDATA[a]b]]>"]);
        let entities = Entities::from_pairs(&[], &[]);
        let mut tok = Tokenizer::new(&input, &entities);
        let mut queue = VecDeque::new();
        let mut tokens = Vec::new();
        while let Ok(true) = tok.step(true, &mut queue) {
            tokens.extend(queue.drain(..));
        }
        assert_eq!(
            tokens,
            vec![
                Token::Comment(Cow::Borrowed(" hi ")),
                Token::Characters(Cow::Borrowed("a]b")),
            ]
        );
    }
}
