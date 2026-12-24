//! `xmlRegExp` of E4X. Every choice in it has only one way to succeed, so it is matched without going back.

use crate::chars::is_space;
use crate::scanner::Scanner;

/// One tag, with the text before it.
#[derive(Debug)]
pub struct Tag {
    pub is_end_tag: bool,
    pub name: (usize, usize),
    pub is_closed: bool,
    pub end: usize,
}

fn is_name(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || matches!(letter, '-' | ':' | '_' | '.')
}

/// Remembers where the searches for closing characters ended, so that many unclosed ones stay fast.
#[derive(Debug, Default)]
pub struct Matcher {
    brace: Next,
    bracket: Next,
    single: Next,
    double: Next,
}

#[derive(Debug, Default)]
struct Next(Option<(usize, usize)>);

impl Next {
    fn find(&mut self, input: &Scanner, from: usize, letter: char) -> Option<usize> {
        let found = match self.0 {
            Some((since, found)) if since <= from && from <= found => found,
            _ => input.find(from, |_, other| other == letter),
        };
        self.0 = Some((from, found));
        (found < input.len()).then_some(found)
    }
}

fn skip_space(input: &Scanner, from: usize) -> usize {
    input.find(from, |_, letter| !is_space(letter))
}

impl Matcher {
    /// `{[^}]+?}`, and where it ends.
    fn braces(&mut self, input: &Scanner, at: usize) -> Option<usize> {
        if input.get(at) != Some('{') || matches!(input.get(at + 1), None | Some('}')) {
            return None;
        }
        self.brace.find(input, at + 2, '}').map(|end| end + 1)
    }

    /// `{([^{}]|{[^}]+?})+?}`.
    fn nested(&mut self, input: &Scanner, at: usize) -> Option<usize> {
        let mut at = at + 1;
        let mut items = 0;
        loop {
            match input.get(at)? {
                '}' => return (items > 0).then_some(at + 1),
                '{' => at = self.braces(input, at)?,
                _ => at += 1,
            }
            items += 1;
        }
    }

    fn value(&mut self, input: &Scanner, at: usize) -> Option<usize> {
        match input.get(at)? {
            '\'' => self.single.find(input, at + 1, '\'').map(|end| end + 1),
            '"' => self.double.find(input, at + 1, '"').map(|end| end + 1),
            '{' => self.nested(input, at),
            _ => None,
        }
    }

    /// The attributes of a tag, or `None` when a value is missing.
    fn attributes(&mut self, input: &Scanner, mut at: usize) -> Option<usize> {
        loop {
            let next = skip_space(input, at);
            if input.get(next) == Some('{') {
                at = self.braces(input, next)?;
                continue;
            }
            if next == at || !input.get(next).is_some_and(is_name) {
                return Some(at);
            }
            at = input.find(next, |_, letter| !is_name(letter));
            let equals = skip_space(input, at);
            if input.get(equals) == Some('=') {
                at = self.value(input, skip_space(input, equals + 1))?;
            }
        }
    }

    fn name(&mut self, input: &Scanner, at: usize) -> usize {
        match input.get(at) {
            Some(letter) if is_name(letter) => input.find(at, |_, letter| !is_name(letter)),
            Some('{') => self.braces(input, at).unwrap_or(at),
            Some('!') if input.starts_at(at, "![CDATA[") => {
                let close = self.bracket.find(input, at + 8, ']');
                close
                    .filter(|&close| input.starts_at(close, "]]"))
                    .map_or(at, |close| close + 2)
            }
            _ => at,
        }
    }

    fn tag_at(&mut self, input: &Scanner, open: usize) -> Option<Tag> {
        let is_end_tag = input.get(open + 1) == Some('/');
        let start = open + 1 + usize::from(is_end_tag);
        let name_end = self.name(input, start);
        let after = self.attributes(input, name_end)?;
        let mut at = skip_space(input, after);
        let is_closed = input.get(at) == Some('/');
        at = skip_space(input, at + usize::from(is_closed));
        (input.get(at) == Some('>')).then_some(Tag {
            is_end_tag,
            name: (start, name_end),
            is_closed,
            end: at + 1,
        })
    }

    /// The first tag from `from` on, and how many places were tried.
    pub fn next_tag(&mut self, input: &Scanner, from: usize) -> (Option<Tag>, usize) {
        let mut open = from;
        let mut tried = 0;
        loop {
            open = input.find(open, |_, letter| letter == '<');
            if open >= input.len() {
                return (None, tried);
            }
            tried += 1;
            if let Some(tag) = self.tag_at(input, open) {
                return (Some(tag), tried);
            }
            open += 1;
        }
    }
}
