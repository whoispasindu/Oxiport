//! Keys, and pairs of a key and a value.

use super::{MOST_DEEP, Parser, is_space};
use crate::tree::{Done, Key, KeyKind, NotMine, Value};

impl<'a> Parser<'a> {
    /// `Parser._parse_key_value`.
    pub(super) fn key_value(&mut self, has_comment: bool) -> Done<(Vec<usize>, Value<'a>)> {
        let indent = self.skip(is_space);
        let key = self.key()?;
        let start = self.at;
        self.skip(is_space);
        self.expect(b'=')?;
        self.skip(is_space);
        let &last = key.last().ok_or(NotMine)?;
        self.tree.key_mut(last)?.sep = self.since(start);
        self.depth += key.len();
        let mut value = self.value()?;
        self.depth -= key.len();
        let trivia = &mut value.trivia;
        if has_comment {
            let before = trivia.comment_ws;
            self.comment(trivia, true)?;
            if !before.is_empty() {
                trivia.comment_ws = before;
            }
        } else {
            trivia.trail = "";
        }
        trivia.indent = indent.into();
        Ok((key, value))
    }

    /// `Parser._parse_key`: the parts between the dots.
    pub(super) fn key(&mut self) -> Done<Vec<usize>> {
        let mut parts = vec![self.simple_key()?];
        while self.peek() == Some(b'.') {
            if self.depth + parts.len() >= MOST_DEEP {
                return Err(NotMine);
            }
            self.at += 1;
            parts.push(self.simple_key()?);
        }
        Ok(parts)
    }

    fn simple_key(&mut self) -> Done<usize> {
        let start = self.at;
        self.skip(is_space);
        let (text, kind) = match self.peek() {
            Some(b'"' | b'\'') => self.quoted_key()?,
            _ => {
                let text = self.skip(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte));
                if text.is_empty() {
                    return Err(NotMine);
                }
                (text.into(), KeyKind::Bare)
            }
        };
        self.skip(is_space);
        Ok(self.tree.add_key(Key {
            text,
            original: self.since(start),
            kind,
            sep: "",
            is_dotted: false,
        }))
    }

    /// Whether two keys have the same parts.
    pub(super) fn is_same(&self, one: &[usize], other: &[usize]) -> Done<bool> {
        Ok(one.len() == other.len() && self.starts_with(one, other)?)
    }

    /// Whether the first parts of a key are those of another key.
    pub(super) fn starts_with(&self, key: &[usize], start: &[usize]) -> Done<bool> {
        if key.len() < start.len() {
            return Ok(false);
        }
        for (&one, &other) in key.iter().zip(start) {
            if self.tree.key(one)?.text != self.tree.key(other)?.text {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
