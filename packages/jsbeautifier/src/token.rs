//! `core/token.py` and the streams of tokens. Tokens are numbers in one list.

use std::rc::Rc;

use crate::directives::Directives;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Start,
    Eof,
    StartExpr,
    EndExpr,
    StartBlock,
    EndBlock,
    Word,
    Reserved,
    Semicolon,
    Str,
    Equals,
    Operator,
    Comma,
    BlockComment,
    Comment,
    Dot,
    Unknown,
}

#[derive(Debug)]
pub struct Token {
    pub kind: Kind,
    pub text: Rc<str>,
    pub newlines: usize,
    pub whitespace_before: Rc<str>,
    pub comments_before: Vec<usize>,
    pub previous: Option<usize>,
    pub opened: Option<usize>,
    pub directives: Option<Rc<Directives>>,
}

impl Token {
    pub fn new(kind: Kind, text: &str) -> Self {
        Self {
            kind,
            text: text.into(),
            newlines: 0,
            whitespace_before: "".into(),
            comments_before: Vec::new(),
            previous: None,
            opened: None,
            directives: None,
        }
    }

    pub fn is_comment(&self) -> bool {
        matches!(
            self.kind,
            Kind::Comment | Kind::BlockComment | Kind::Unknown
        )
    }
}

/// The token that the flags of the beautifier start with.
pub const FIRST_FLAGS: usize = 0;
/// The token before the first one.
pub const START: usize = 1;

/// All tokens, and the ones that are not comments in their order.
#[derive(Debug)]
pub struct Tokens {
    pub all: Vec<Token>,
    pub main: Vec<usize>,
}

impl Tokens {
    pub fn new() -> Self {
        Self {
            all: vec![
                Token::new(Kind::StartBlock, ""),
                Token::new(Kind::Start, ""),
            ],
            main: Vec::new(),
        }
    }
}
