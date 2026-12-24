//! The `smartquotes` rule.

use std::collections::BTreeMap;

use pyo3::prelude::*;

use crate::chars::{char_at, char_before, cut, is_md_whitespace, is_punct};
use crate::config::{Context, Outcome, Stop};
use crate::token::Token;

/// The most quotes that can wait for their end.
const MAX_OPENERS: usize = 1000;
const APOSTROPHE: &str = "\u{2019}";

#[derive(Clone, Copy)]
struct Opener {
    token: usize,
    pos: usize,
    single: bool,
    level: i64,
    /// The nearest opener below of the other kind.
    other: Option<usize>,
}

/// Token to the places in it that change.
type Changes<'q> = BTreeMap<usize, Vec<(usize, &'q str)>>;

struct Quotes<'q> {
    marks: &'q [String; 4],
    stack: Vec<Opener>,
    changes: Changes<'q>,
}

fn is_break(token: &Token) -> bool {
    matches!(token.kind, "softbreak" | "hardbreak")
}

/// The character before a quote, which can be in an earlier token.
fn previous(tokens: &[Token], index: usize, pos: usize) -> char {
    let text = tokens.get(index).map_or("", |t| t.content.as_str());
    if let Some(found) = char_before(text, pos) {
        return found;
    }
    tokens
        .get(..index)
        .unwrap_or_default()
        .iter()
        .rev()
        .take_while(|t| !is_break(t))
        .find_map(|t| t.content.chars().next_back())
        .unwrap_or(' ')
}

fn following(tokens: &[Token], index: usize, pos: usize) -> char {
    let text = tokens.get(index).map_or("", |t| t.content.as_str());
    if let Some(found) = char_at(text, pos) {
        return found;
    }
    tokens
        .get(index + 1..)
        .unwrap_or_default()
        .iter()
        .take_while(|t| !is_break(t))
        .find_map(|t| t.content.chars().next())
        .unwrap_or(' ')
}

/// Whether the quote can open and close.
fn abilities(before: char, after: char, quote: u8) -> Outcome<(bool, bool)> {
    let (last_punct, next_punct) = (is_punct(before)?, is_punct(after)?);
    let (last_space, next_space) = (is_md_whitespace(before), is_md_whitespace(after));
    let mut open = !(next_space || (next_punct && !(last_space || last_punct)));
    let mut close = !(last_space || (last_punct && !(next_space || next_punct)));
    if after == '"' && quote == b'"' && before.is_ascii_digit() {
        (open, close) = (false, false);
    }
    if open && close {
        (open, close) = (last_punct, next_punct);
    }
    Ok((open, close))
}

impl<'q> Quotes<'q> {
    fn change(&mut self, token: usize, pos: usize, mark: &'q str) {
        self.changes.entry(token).or_default().push((pos, mark));
    }

    /// Ends the innermost opener of the same kind, if it is on the same level.
    fn close(&mut self, token: usize, pos: usize, single: bool, level: i64) -> bool {
        let found = match self.stack.last() {
            Some(top) if top.single != single => top.other,
            Some(_) => Some(self.stack.len() - 1),
            None => None,
        };
        let Some((at, opener)) = found.and_then(|at| Some((at, *self.stack.get(at)?))) else {
            return false;
        };
        if opener.level != level {
            return false;
        }
        let marks = self.marks;
        let [open, close] = if single {
            [&marks[2], &marks[3]]
        } else {
            [&marks[0], &marks[1]]
        };
        self.change(token, pos, close);
        self.change(opener.token, opener.pos, open);
        self.stack.truncate(at);
        true
    }

    fn open(&mut self, token: usize, pos: usize, single: bool, level: i64) {
        let other = match self.stack.last() {
            Some(top) if top.single == single => top.other,
            _ => self.stack.len().checked_sub(1),
        };
        self.stack.push(Opener {
            token,
            pos,
            single,
            level,
            other,
        });
    }

    /// Handles one quote. Gives false if there are too many openers.
    fn quote(&mut self, tokens: &[Token], index: usize, pos: usize, quote: u8) -> Outcome<bool> {
        let level = tokens.get(index).map_or(0, |t| t.level);
        let before = previous(tokens, index, pos);
        let after = following(tokens, index, pos + 1);
        let (open, close) = abilities(before, after, quote)?;
        let single = quote == b'\'';
        if !open && !close {
            if single {
                self.change(index, pos, APOSTROPHE);
            }
            return Ok(true);
        }
        if close && self.close(index, pos, single, level) {
            return Ok(true);
        }
        if open {
            if self.stack.len() >= MAX_OPENERS {
                return Ok(false);
            }
            self.open(index, pos, single, level);
        } else if close && single {
            self.change(index, pos, APOSTROPHE);
        }
        Ok(true)
    }
}

/// Puts the replacements into the text.
fn apply(text: &str, mut changes: Vec<(usize, &str)>) -> String {
    changes.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (pos, mark) in changes {
        out.push_str(cut(text, done, pos));
        out.push_str(mark);
        done = pos + 1;
    }
    out.push_str(cut(text, done, text.len()));
    out
}

fn process(tokens: &mut [Token], marks: &[String; 4], context: &mut Context<'_>) -> Outcome<()> {
    let mut quotes = Quotes {
        marks,
        stack: Vec::new(),
        changes: BTreeMap::new(),
    };
    for (index, token) in tokens.iter().enumerate() {
        while quotes.stack.last().is_some_and(|o| o.level > token.level) {
            quotes.stack.pop();
        }
        if token.kind != "text" {
            continue;
        }
        for (pos, quote) in token.content.match_indices(['"', '\'']) {
            context.watch.step()?;
            let quote = quote.as_bytes().first().copied().unwrap_or(b'"');
            if !quotes.quote(tokens, index, pos, quote)? {
                return Ok(());
            }
        }
    }
    for (index, changes) in quotes.changes {
        if let Some(token) = tokens.get_mut(index) {
            token.content = apply(&token.content, changes);
        }
    }
    Ok(())
}

fn quote_marks(context: &Context<'_>) -> Outcome<[String; 4]> {
    let quotes = context.config.quotes.as_ref().ok_or(Stop::Decline)?;
    Python::attach(|py| {
        let mut marks: [String; 4] = Default::default();
        for (mark, quote) in marks.iter_mut().zip(quotes) {
            *mark = quote
                .bind(py)
                .to_cow()
                .map_err(|_| Stop::Decline)?
                .into_owned();
        }
        Ok(marks)
    })
}

pub fn smartquotes(tokens: &mut [Token], context: &mut Context<'_>) -> Outcome<()> {
    let mut marks = None;
    for token in tokens.iter_mut().filter(|t| t.kind == "inline") {
        if !token.content.contains(['"', '\'']) {
            continue;
        }
        let Some(children) = token.children.as_mut() else {
            continue;
        };
        if marks.is_none() {
            marks = Some(quote_marks(context)?);
        }
        if let Some(marks) = &marks {
            process(children, marks, context)?;
        }
    }
    Ok(())
}
