//! Shared scanner for whole files and incremental tokenization.

mod batch;
pub(crate) use batch::Batch;
mod fstring;
mod lex;
mod number;
mod scan;
mod unicode;

use crate::stop::{Found, Stop, Watch};
use Kind::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Str,
    Number,
    Name,
    Error,
    Newline,
    Indent,
    Dedent,
    BadDedent,
    FString,
    FStart,
    FEnd,
    Op,
    End,
    Comment,
}

/// The order of the PythonTokenTypes enumeration.
pub(crate) const KINDS: [Kind; 13] = [
    Str, Number, Name, Error, Newline, Indent, Dedent, BadDedent, FString, FStart, FEnd, Op, End,
];

pub(crate) type Position = (i64, usize);

#[derive(Debug)]
pub(crate) struct Token {
    pub kind: Kind,
    pub value: String,
    pub pos: Position,
    pub prefix: String,
}

impl Token {
    fn empty(kind: Kind, pos: Position) -> Self {
        Self {
            kind,
            value: String::new(),
            pos,
            prefix: String::new(),
        }
    }
}

pub(crate) struct Scanner {
    walrus: bool,
    pub indents: Vec<usize>,
    pub level: usize,
    pub fresh: bool,
    pub prefix: String,
    pub tokens: Vec<Token>,
    strings: Vec<fstring::Frame>,
    continued: Option<(&'static str, Token)>,
    watch: Watch,
}

impl Scanner {
    pub fn new(walrus: bool) -> Self {
        Self {
            walrus,
            indents: vec![0],
            level: 0,
            fresh: true,
            prefix: String::new(),
            tokens: Vec::new(),
            strings: Vec::new(),
            continued: None,
            watch: Watch::default(),
        }
    }

    pub fn complete(&self) -> bool {
        self.strings.is_empty() && self.continued.is_none()
    }

    fn dedent(&mut self, pos: Position) -> Found<()> {
        while self.indents.last().copied().ok_or(Stop::NotMine)? > pos.1 {
            self.watch.step()?;
            self.indents.pop();
            if self.indents.last().copied().ok_or(Stop::NotMine)? < pos.1 {
                self.tokens.push(Token::empty(BadDedent, pos));
                self.indents.push(pos.1);
                break;
            }
            self.tokens.push(Token::empty(Dedent, pos));
        }
        Ok(())
    }

    fn indent(&mut self, pos: Position) -> Found<()> {
        self.fresh = false;
        if self.level == 0 && self.strings.is_empty() {
            if pos.1 > *self.indents.last().ok_or(Stop::NotMine)? {
                self.tokens.push(Token::empty(Indent, pos));
                self.indents.push(pos.1);
            }
            self.dedent(pos)?;
        }
        Ok(())
    }

    pub fn finish(&mut self, pos: Position) -> Found<()> {
        if let Some((_, mut token)) = self.continued.take() {
            token.kind = Error;
            self.tokens.push(token);
        }
        if let Some(mut f) = self.strings.pop()
            && !f.previous.is_empty()
        {
            self.tokens.push(f.take());
        }
        while self.indents.len() > 1 {
            self.watch.step()?;
            self.indents.pop();
            self.tokens.push(Token::empty(Dedent, pos));
        }
        let mut end = Token::empty(End, pos);
        end.prefix = std::mem::take(&mut self.prefix);
        self.tokens.push(end);
        Ok(())
    }
}

struct Cursor<'a> {
    rest: &'a str,
    pos: Position,
    leading: bool,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Found<&'a str> {
        let (part, tail) = self.rest.split_at_checked(n).ok_or(Stop::NotMine)?;
        self.pos.1 = self
            .pos
            .1
            .checked_add(part.chars().count())
            .ok_or(Stop::NotMine)?;
        self.rest = tail;
        Ok(part)
    }
}
