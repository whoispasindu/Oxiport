//! What the tokenizer gives to the tree construction.

use std::borrow::Cow;

/// Text that is a part of the input, or new text.
pub type Text<'a> = Cow<'a, str>;

/// One token of the document.
#[derive(Debug, Clone, PartialEq)]
pub enum Token<'a> {
    Characters(Text<'a>),
    Space(Text<'a>),
    Start(Tag<'a>),
    End(Tag<'a>),
    Comment(Text<'a>),
    Doctype(Doctype<'a>),
    Error(ParseError<'a>),
}

/// A start tag or an end tag. The name is lower case, every attribute name appears once.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag<'a> {
    pub name: Text<'a>,
    pub attributes: Vec<(Text<'a>, Text<'a>)>,
    pub self_closing: bool,
}

/// A document type declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Doctype<'a> {
    pub name: Text<'a>,
    pub public_id: Option<Text<'a>>,
    pub system_id: Option<Text<'a>>,
    pub correct: bool,
}

/// A parse error: a key of the original's table `E` and the values for its message.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError<'a> {
    pub code: &'static str,
    pub detail: Detail<'a>,
}

/// The dictionary `datavars` of an error.
#[derive(Debug, Clone, PartialEq)]
pub enum Detail<'a> {
    None,
    /// `{"data": ...}`
    Data(Text<'a>),
    /// `{"charAsInt": ...}`
    CharAsInt(u64),
}

/// Where the tokenizer goes on. The tree construction sets it after some start tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    Data,
    Rcdata,
    Rawtext,
    Script,
    Plaintext,
}
