//! Tokens, as long as they are Rust data.

use std::borrow::Cow;
use std::sync::Arc;

pub enum Attr {
    Text(String),
    /// The address or title of a link, which all uses of a reference share.
    Shared(Arc<str>),
    Number(i64),
}

#[derive(Default)]
pub enum Meta {
    #[default]
    None,
    Checked(bool),
    Kind(&'static str),
    Label(String),
    Definition(Box<Definition>),
}

pub struct Definition {
    pub id: String,
    pub title: String,
    pub url: String,
    pub label: String,
}

#[derive(Default)]
pub struct Token {
    pub kind: &'static str,
    pub tag: &'static str,
    pub nesting: i8,
    pub attrs: Vec<(&'static str, Attr)>,
    pub map: Option<(usize, usize)>,
    pub level: i64,
    pub children: Option<Vec<Token>>,
    pub content: String,
    pub markup: Cow<'static, str>,
    pub info: Cow<'static, str>,
    pub meta: Meta,
    pub block: bool,
    pub hidden: bool,
}

impl Token {
    pub fn new(kind: &'static str, tag: &'static str, nesting: i8) -> Self {
        Token {
            kind,
            tag,
            nesting,
            ..Token::default()
        }
    }

    pub fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, v)| v)
    }

    /// `attrSet`: a name that is there keeps its place.
    pub fn set_attr(&mut self, name: &'static str, value: Attr) {
        match self.attrs.iter_mut().find(|(key, _)| *key == name) {
            Some(found) => found.1 = value,
            None => self.attrs.push((name, value)),
        }
    }

    pub fn join_attr(&mut self, name: &'static str, value: &str) {
        let joined = match self.attr(name) {
            Some(Attr::Text(old)) => format!("{old} {value}"),
            Some(Attr::Shared(old)) => format!("{old} {value}"),
            _ => value.to_owned(),
        };
        self.set_attr(name, Attr::Text(joined));
    }
}
