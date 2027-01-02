//! HTML5 tokenizer matching `html5lib._tokenizer.HTMLTokenizer`.

mod attr;
mod buf;
mod comment;
mod data;
mod doctype;
mod doctype_id;
mod reference;
mod script;
mod tag;

use std::collections::VecDeque;

use crate::entities::Entities;
use crate::input::{Cursor, Input};
use crate::stop::{Found, Watch};
use crate::token::{Content, Text, Token};

use self::attr::AttrState;
use self::buf::{CurrentDoctype, CurrentTag, TextBuf, parse_error};
use self::comment::CommentState;
use self::data::DataState;
use self::doctype::DoctypeState;
use self::script::ScriptState;
use self::tag::TagState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Data(DataState),
    Script(ScriptState),
    Tag(TagState),
    Attr(AttrState),
    Comment(CommentState),
    Doctype(DoctypeState),
}

/// Stateful HTML5 tokenizer driven one state transition at a time.
#[derive(Debug)]
pub struct Tokenizer<'a> {
    cursor: Cursor<'a>,
    entities: &'a Entities,
    state: State,
    tag: CurrentTag,
    comment: TextBuf,
    doctype: CurrentDoctype,
    temporary_buffer: String,
    last_token_name: Option<Text<'a>>,
    watch: Watch,
}

impl<'a> Tokenizer<'a> {
    /// Creates a tokenizer over `input` using `entities`.
    pub fn new(input: &'a Input, entities: &'a Entities) -> Self {
        Self {
            cursor: Cursor::new(input),
            entities,
            state: State::Data(DataState::Data),
            tag: CurrentTag::default(),
            comment: TextBuf::Empty,
            doctype: CurrentDoctype::default(),
            temporary_buffer: String::new(),
            last_token_name: None,
            watch: Watch::default(),
        }
    }

    /// Runs one state step, queuing any input errors first and then the step's tokens.
    pub fn step(&mut self, foreign: bool, queue: &mut VecDeque<Token<'a>>) -> Found<bool> {
        self.watch.step()?;
        let base = queue.len();
        let keep_going = self.dispatch(foreign, queue)?;
        if !keep_going {
            queue.truncate(base);
            self.cursor.take_errors();
            return Ok(false);
        }
        let errors = self.cursor.take_errors();
        if errors > 0 {
            if base == 0 {
                for _ in 0..errors {
                    queue.push_front(parse_error("invalid-codepoint"));
                }
            } else {
                for _ in 0..errors {
                    queue.insert(base, parse_error("invalid-codepoint"));
                }
            }
        }
        Ok(true)
    }

    /// Switches the tokenizer to a content state chosen by tree construction.
    pub fn set_content(&mut self, content: Content) {
        self.state = State::Data(match content {
            Content::Data => DataState::Data,
            Content::Rcdata => DataState::Rcdata,
            Content::Rawtext => DataState::Rawtext,
            Content::Script => DataState::ScriptData,
            Content::Plaintext => DataState::Plaintext,
        });
    }

    /// Returns the stream `(line, column)` at the current position.
    pub fn position(&mut self) -> (usize, usize) {
        self.cursor.position()
    }

    pub(super) fn is_appropriate_end_tag(&self) -> bool {
        let Some(name) = &self.last_token_name else {
            return false;
        };
        if name.is_ascii() {
            name.eq_ignore_ascii_case(&self.temporary_buffer)
        } else {
            name.to_lowercase() == self.temporary_buffer.to_ascii_lowercase()
        }
    }

    fn dispatch(&mut self, foreign: bool, queue: &mut VecDeque<Token<'a>>) -> Found<bool> {
        match self.state {
            State::Data(s) => self.dispatch_data(s, queue),
            State::Script(s) => self.dispatch_script(s, queue),
            State::Tag(s) => self.dispatch_tag(s, queue),
            State::Attr(s) => self.dispatch_attr(s, queue),
            State::Comment(s) => self.dispatch_comment(s, foreign, queue),
            State::Doctype(s) => self.dispatch_doctype(s, queue),
        }
    }
}

#[cfg(test)]
pub(super) fn tokenize_all<'a>(input: &'a Input, entities: &'a Entities) -> Vec<Token<'a>> {
    let mut tok = Tokenizer::new(input, entities);
    let mut queue = VecDeque::new();
    let mut out = Vec::new();
    while let Ok(true) = tok.step(false, &mut queue) {
        out.extend(queue.drain(..));
    }
    out
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::collections::VecDeque;

    use crate::entities::Entities;
    use crate::input::Input;
    use crate::token::{Content, Tag, Token};

    use super::Tokenizer;

    #[test]
    fn tokenizes_basic_document_and_content_switch() {
        let input = Input::new(&["<TITLE>a &amp; b</TITLE>"]);
        let entities = Entities::from_pairs(&[("amp;", "&")], &[]);
        let mut tok = Tokenizer::new(&input, &entities);
        let mut queue = VecDeque::new();
        let mut tokens = Vec::new();
        while let Ok(true) = tok.step(false, &mut queue) {
            while let Some(token) = queue.pop_front() {
                if matches!(&token, Token::Start(Tag { name, .. }) if name == "title") {
                    tok.set_content(Content::Rcdata);
                }
                tokens.push(token);
            }
        }
        assert_eq!(tokens.len(), 6);
        assert_eq!(tokens.get(1), Some(&Token::Characters(Cow::Borrowed("a "))));
        assert_eq!(tokens.get(2), Some(&Token::Characters(Cow::Borrowed("&"))));
        assert_eq!(tokens.get(3), Some(&Token::Space(Cow::Borrowed(" "))));
        assert_eq!(tokens.get(4), Some(&Token::Characters(Cow::Borrowed("b"))));
    }
}
