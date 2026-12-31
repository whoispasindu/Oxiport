//! Start tags on their way into the tree, and details of parse errors.

use std::borrow::Cow;

use crate::adjust::{adjust_foreign_attribute, adjust_mathml_attribute, adjust_svg_attribute};
use crate::names::Namespace;
use crate::token::{Detail, Tag, Text};

/// A start tag token with acknowledgement and optional explicit namespace.
#[derive(Debug, Clone)]
pub struct StartTag<'a> {
    pub name: Text<'a>,
    pub attributes: Vec<(Text<'a>, Text<'a>)>,
    pub self_closing: bool,
    pub acked: bool,
    pub namespace: Option<Namespace>,
}

impl<'a> StartTag<'a> {
    /// Builds a `StartTag` from a tokenizer `Tag`.
    pub fn from_tag(tag: Tag<'a>) -> Self {
        Self {
            name: tag.name,
            attributes: tag.attributes,
            self_closing: tag.self_closing,
            acked: false,
            namespace: None,
        }
    }

    /// Creates an implied start tag with no attributes.
    pub fn implied(name: &'static str) -> Self {
        Self {
            name: Cow::Borrowed(name),
            attributes: Vec::new(),
            self_closing: false,
            acked: false,
            namespace: None,
        }
    }

    /// Looks up an attribute value by exact name.
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k.as_ref() == key)
            .map(|(_, v)| v.as_ref())
    }

    /// Takes the attributes as owned `(String, String)` pairs.
    pub fn take_owned_attrs(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.attributes)
            .into_iter()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect()
    }

    /// Adjusts MathML attribute names.
    pub fn adjust_mathml_attributes(&mut self) {
        for (key, _) in &mut self.attributes {
            if let Some(mapped) = adjust_mathml_attribute(key) {
                *key = Cow::Borrowed(mapped);
            }
        }
    }

    /// Adjusts SVG attribute names.
    pub fn adjust_svg_attributes(&mut self) {
        for (key, _) in &mut self.attributes {
            if let Some(mapped) = adjust_svg_attribute(key) {
                *key = Cow::Borrowed(mapped);
            }
        }
    }

    /// Adjusts foreign attribute names to ElementTree `{namespace}local` keys.
    pub fn adjust_foreign_attributes(&mut self) {
        for (key, _) in &mut self.attributes {
            if let Some(mapped) = adjust_foreign_attribute(key) {
                *key = Cow::Borrowed(mapped);
            }
        }
    }
}

/// Owned error detail saved for `parser.errors`.
#[derive(Debug, Clone)]
pub enum OwnedDetail {
    None,
    Name(String),
    Data(String),
    CharAsInt(u64),
    Pairs(Vec<(&'static str, String)>),
}

impl OwnedDetail {
    /// Converts a borrowed tokenizer error detail into an owned detail.
    pub fn from_detail(detail: Detail<'_>) -> Self {
        match detail {
            Detail::None => Self::None,
            Detail::Data(s) => Self::Data(s.into_owned()),
            Detail::CharAsInt(n) => Self::CharAsInt(n),
        }
    }
}
