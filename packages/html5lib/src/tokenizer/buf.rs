//! Scratch buffers and helpers shared by tokenizer states.

use std::borrow::Cow;
use std::collections::HashSet;

use crate::token::{Detail, Doctype, ParseError, Text, Token};

const ATTR_SET_THRESHOLD: usize = 16;

#[derive(Debug, Default, Clone)]
pub(super) enum TextBuf {
    #[default]
    Empty,
    Slice(usize, usize),
    Owned(String),
}

impl TextBuf {
    pub(super) fn push_range(&mut self, input: &str, start: usize, end: usize) {
        if start >= end {
            return;
        }
        match self {
            Self::Empty => *self = Self::Slice(start, end),
            Self::Slice(_, prev_end) if *prev_end == start => *prev_end = end,
            Self::Slice(s, e) => {
                let mut owned = String::from(input.get(*s..*e).unwrap_or(""));
                owned.push_str(input.get(start..end).unwrap_or(""));
                *self = Self::Owned(owned);
            }
            Self::Owned(owned) => owned.push_str(input.get(start..end).unwrap_or("")),
        }
    }

    pub(super) fn push_char(&mut self, input: &str, ch: char) {
        if let Self::Owned(owned) = self {
            owned.push(ch);
            return;
        }
        let mut owned = self.copy_to_string(input);
        owned.push(ch);
        *self = Self::Owned(owned);
    }

    pub(super) fn push_str(&mut self, input: &str, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Self::Owned(owned) = self {
            owned.push_str(text);
            return;
        }
        let mut owned = self.copy_to_string(input);
        owned.push_str(text);
        *self = Self::Owned(owned);
    }

    pub(super) fn as_str<'a>(&'a self, input: &'a str) -> &'a str {
        match self {
            Self::Empty => "",
            Self::Slice(s, e) => input.get(*s..*e).unwrap_or(""),
            Self::Owned(owned) => owned.as_str(),
        }
    }

    pub(super) fn make_lower_ascii(&mut self, input: &str) {
        match self {
            Self::Empty => {}
            Self::Slice(s, e) => {
                let slice = input.get(*s..*e).unwrap_or("");
                if slice.bytes().any(|b| b.is_ascii_uppercase()) {
                    *self = Self::Owned(slice.to_ascii_lowercase());
                }
            }
            Self::Owned(owned) => owned.make_ascii_lowercase(),
        }
    }

    pub(super) fn into_text(self, input: &str) -> Text<'_> {
        match self {
            Self::Empty => Cow::Borrowed(""),
            Self::Slice(s, e) => Cow::Borrowed(input.get(s..e).unwrap_or("")),
            Self::Owned(owned) => Cow::Owned(owned),
        }
    }

    pub(super) fn into_lower_ascii(self, input: &str) -> Text<'_> {
        match self {
            Self::Empty => Cow::Borrowed(""),
            Self::Slice(s, e) => {
                let slice = input.get(s..e).unwrap_or("");
                if slice.bytes().any(|b| b.is_ascii_uppercase()) {
                    Cow::Owned(slice.to_ascii_lowercase())
                } else {
                    Cow::Borrowed(slice)
                }
            }
            Self::Owned(mut owned) => {
                owned.make_ascii_lowercase();
                Cow::Owned(owned)
            }
        }
    }

    fn copy_to_string(&self, input: &str) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Slice(s, e) => String::from(input.get(*s..*e).unwrap_or("")),
            Self::Owned(owned) => owned.clone(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct CurrentTag {
    pub is_end: bool,
    pub name: TextBuf,
    pub attrs: Vec<(TextBuf, TextBuf)>,
    pub self_closing: bool,
    has_duplicates: bool,
    use_set: bool,
    seen_names: HashSet<String>,
}

impl CurrentTag {
    pub(super) fn reset(&mut self, is_end: bool, name: TextBuf) {
        self.clear_attrs();
        self.is_end = is_end;
        self.self_closing = false;
        self.name = name;
    }

    pub(super) fn clear_attrs(&mut self) {
        self.attrs.clear();
        self.seen_names.clear();
        self.use_set = false;
        self.has_duplicates = false;
    }

    pub(super) fn push_attr_range(&mut self, start: usize, end: usize) {
        self.attrs
            .push((TextBuf::Slice(start, end), TextBuf::Empty));
    }

    pub(super) fn push_attr_owned(&mut self, name: &str) {
        self.attrs
            .push((TextBuf::Owned(name.to_owned()), TextBuf::Empty));
    }

    pub(super) fn finalize_last_attr_name(&mut self, input: &str) -> bool {
        let Some((last_name, _)) = self.attrs.last_mut() else {
            return false;
        };
        last_name.make_lower_ascii(input);
        let prev_len = self.attrs.len().saturating_sub(1);
        let target = self
            .attrs
            .last()
            .map(|(k, _)| k.as_str(input))
            .unwrap_or("");
        let is_dup = if !self.use_set && self.attrs.len() <= ATTR_SET_THRESHOLD {
            self.attrs
                .get(..prev_len)
                .unwrap_or(&[])
                .iter()
                .any(|(k, _)| k.as_str(input) == target)
        } else {
            if !self.use_set {
                self.use_set = true;
                for (k, _) in self.attrs.get(..prev_len).unwrap_or(&[]) {
                    self.seen_names.insert(k.as_str(input).to_owned());
                }
            }
            !self.seen_names.insert(target.to_owned())
        };
        if is_dup {
            self.has_duplicates = true;
        }
        is_dup
    }

    pub(super) fn take_start_attrs<'a>(&mut self, input: &'a str) -> Vec<(Text<'a>, Text<'a>)> {
        if self.attrs.is_empty() {
            self.clear_attrs();
            return Vec::new();
        }
        let has_dups = self.has_duplicates;
        let count = self.attrs.len();
        let mut out = Vec::with_capacity(count);
        if !has_dups {
            for (k, v) in self.attrs.drain(..) {
                out.push((k.into_text(input), v.into_text(input)));
            }
        } else if count <= ATTR_SET_THRESHOLD {
            for (k, v) in self.attrs.drain(..) {
                let key = k.into_text(input);
                if !out.iter().any(|(prev, _)| prev.as_ref() == key.as_ref()) {
                    out.push((key, v.into_text(input)));
                }
            }
        } else {
            self.seen_names.clear();
            for (k, v) in self.attrs.drain(..) {
                let key = k.into_text(input);
                if self.seen_names.insert(key.as_ref().to_owned()) {
                    out.push((key, v.into_text(input)));
                }
            }
        }
        self.clear_attrs();
        out
    }
}

#[derive(Debug, Default)]
pub(super) struct CurrentDoctype {
    pub name: TextBuf,
    pub public_id: Option<TextBuf>,
    pub system_id: Option<TextBuf>,
    pub correct: bool,
}

impl CurrentDoctype {
    pub(super) fn reset(&mut self) {
        self.name = TextBuf::Empty;
        self.public_id = None;
        self.system_id = None;
        self.correct = true;
    }

    pub(super) fn take<'a>(&mut self, input: &'a str) -> Doctype<'a> {
        Doctype {
            name: std::mem::take(&mut self.name).into_text(input),
            public_id: self.public_id.take().map(|buf| buf.into_text(input)),
            system_id: self.system_id.take().map(|buf| buf.into_text(input)),
            correct: self.correct,
        }
    }
}

pub(super) fn is_space(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\x0C' | ' ' | '\r')
}

pub(super) fn parse_error(code: &'static str) -> Token<'static> {
    Token::Error(ParseError {
        code,
        detail: Detail::None,
    })
}

pub(super) fn parse_error_data<'a>(code: &'static str, data: Text<'a>) -> Token<'a> {
    Token::Error(ParseError {
        code,
        detail: Detail::Data(data),
    })
}

pub(super) fn parse_error_int(code: &'static str, value: u64) -> Token<'static> {
    Token::Error(ParseError {
        code,
        detail: Detail::CharAsInt(value),
    })
}

#[cfg(test)]
mod tests {
    use super::{CurrentTag, TextBuf};

    #[test]
    fn text_buf_stays_borrowed_until_modified() {
        let input = "HelloWorld";
        let mut buf = TextBuf::Slice(0, 5);
        buf.push_range(input, 5, 10);
        assert_eq!(buf.as_str(input), "HelloWorld");
        assert_eq!(buf.into_lower_ascii(input).as_ref(), "helloworld");
    }

    #[test]
    fn duplicate_attrs_keep_first_order_and_value() {
        let input = "a1b2a3";
        let mut tag = CurrentTag::default();
        for (k, v, dup) in [(0, 1, false), (2, 3, false), (4, 5, true)] {
            tag.push_attr_range(k, k + 1);
            assert_eq!(tag.finalize_last_attr_name(input), dup);
            if let Some((_, val)) = tag.attrs.last_mut() {
                val.push_range(input, v, v + 1);
            }
        }
        let attrs = tag.take_start_attrs(input);
        assert_eq!(attrs.len(), 2);
        assert_eq!(
            attrs.first().map(|(k, v)| (k.as_ref(), v.as_ref())),
            Some(("a", "1"))
        );
        assert_eq!(
            attrs.get(1).map(|(k, v)| (k.as_ref(), v.as_ref())),
            Some(("b", "2"))
        );
    }
}
