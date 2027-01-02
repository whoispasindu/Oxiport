//! The complete parse before any Python nodes are created.

use std::sync::Arc;

use crate::context::Special;
use crate::specs::Standard;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Math {
    Dollar,
    Dollars,
    Paren,
    EndParen,
    Bracket,
    EndBracket,
}

impl Math {
    pub fn spelling(self) -> &'static str {
        match self {
            Self::Dollar => "$",
            Self::Dollars => "$$",
            Self::Paren => r"\(",
            Self::EndParen => r"\)",
            Self::Bracket => r"\[",
            Self::EndBracket => r"\]",
        }
    }

    pub fn closing(self) -> Option<Self> {
        match self {
            Self::Paren => Some(Self::EndParen),
            Self::Bracket => Some(Self::EndBracket),
            Self::EndParen | Self::EndBracket => None,
            _ => Some(self),
        }
    }

    pub fn inline(self) -> bool {
        matches!(self, Self::Dollar | Self::Paren | Self::EndParen)
    }
}

#[derive(Debug)]
pub enum Parsed<'a> {
    Standard(Arc<Standard>, Vec<Option<Node<'a>>>),
    Verbatim(Box<Node<'a>>, Option<char>),
    Default,
}

#[derive(Debug)]
pub enum Kind<'a> {
    Chars,
    Group(char, char, Vec<Node<'a>>),
    Comment(&'a str, &'a str),
    Macro(&'a str, &'a str, Option<Parsed<'a>>),
    Environment(&'a str, Vec<Node<'a>>, Parsed<'a>),
    Special(Arc<Special>, Option<Parsed<'a>>),
    Math(Math, Math, usize, Vec<Node<'a>>),
}

#[derive(Debug)]
pub struct Node<'a> {
    pub start: usize,
    pub end: usize,
    pub state: usize,
    pub kind: Kind<'a>,
}

impl<'a> Node<'a> {
    pub fn new(start: usize, end: usize, state: usize, kind: Kind<'a>) -> Self {
        Self {
            start,
            end,
            state,
            kind,
        }
    }

    pub fn chars(start: usize, end: usize, state: usize) -> Self {
        Self::new(start, end, state, Kind::Chars)
    }
}
