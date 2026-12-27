//! `InlineProcessor`: the markup inside paragraphs, headers and other elements.

mod code;
mod delimiters;
mod links;
mod markup;
mod place;
mod regions;
mod runs;

pub use delimiters::{Delimiters, Remainder};
pub use markup::html_length;

use code::Ticks;
use links::Brackets;
use runs::Scene;

use crate::doc::Doc;
use crate::text::{Decline, after, part};
use crate::tree::{Id, Kind, Text, Tree};

/// Deeper nesting is left to the original, whose result depends on Python's recursion limit.
const DEEPEST: usize = 40;

/// What placeholders of inline elements start with.
const PREFIX: &str = "\u{2}klzzwxh:";

/// The inline patterns that Rust knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pattern {
    Backtick,
    Escape,
    Reference { is_short: bool, is_image: bool },
    Link { is_image: bool },
    Autolink,
    Automail,
    LineBreak,
    Html,
    Entity,
    Emphasis,
    Footnote,
    Newline,
}

/// What a placeholder stands for.
#[derive(Clone, Debug)]
enum Stashed {
    Element(Id),
    Text(String),
}

/// What comes of a match.
enum Found {
    Replace {
        with: Stashed,
        start: usize,
        end: usize,
    },
    /// The text stays, and the search goes on from here.
    Skip(usize),
}

/// `InlineProcessor` during one run.
pub struct Inline<'a> {
    pub tree: &'a mut Tree,
    pub doc: &'a mut Doc,
    patterns: &'a [Pattern],
    stashed: Vec<Stashed>,
    ticks: Ticks,
    brackets: Brackets,
    delimiters: &'a mut Delimiters,
    /// Changes whenever another text is searched.
    version: usize,
    depth: usize,
}

impl<'a> Inline<'a> {
    pub fn new(
        tree: &'a mut Tree,
        doc: &'a mut Doc,
        patterns: &'a [Pattern],
        delimiters: &'a mut Delimiters,
    ) -> Self {
        Self {
            tree,
            doc,
            patterns,
            stashed: Vec::new(),
            ticks: Ticks::default(),
            brackets: Brackets::default(),
            delimiters,
            version: 0,
            depth: 0,
        }
    }

    /// `__handleInline`: replaces everything that matches with placeholders.
    fn handle(&mut self, mut text: Text, first: usize) -> Result<Text, Decline> {
        if text.kind == Kind::Atomic || text.value.is_empty() {
            return Ok(text);
        }
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(Decline);
        }
        self.version += 1;
        let patterns = self.patterns;
        for (index, &pattern) in patterns.iter().enumerate().skip(first) {
            let mut start = 0;
            while let Some(found) = self.find(pattern, &text, start)? {
                match found {
                    Found::Skip(next) => start = next,
                    Found::Replace {
                        with,
                        start: from,
                        end,
                    } => {
                        if let Stashed::Element(id) = with {
                            self.handle_element(id, index)?;
                        }
                        let placeholder = self.stash(with);
                        start = from + placeholder.len();
                        text.value.replace_range(from..end.max(from), &placeholder);
                        text.kind = Kind::Plain;
                        self.version += 1;
                    }
                }
            }
        }
        self.depth -= 1;
        Ok(text)
    }

    /// Looks for markup inside a new element.
    fn handle_element(&mut self, id: Id, pattern: usize) -> Result<(), Decline> {
        if self.tree[id]
            .text
            .as_ref()
            .is_some_and(|text| text.kind == Kind::Atomic)
        {
            return Ok(());
        }
        let mut ids = vec![id];
        ids.extend(&self.tree[id].children);
        for id in ids {
            if let Some(text) = self.tree[id].text.take() {
                self.tree[id].text = Some(self.handle(text, pattern + 1)?);
            }
            if let Some(tail) = self.tree[id].tail.take() {
                self.tree[id].tail = Some(self.handle(tail, pattern)?);
            }
        }
        self.version += 1;
        Ok(())
    }

    fn stash(&mut self, node: Stashed) -> String {
        self.stashed.push(node);
        format!("{PREFIX}{:04}\u{3}", self.stashed.len() - 1)
    }

    /// The next match from an index on.
    fn find(
        &mut self,
        pattern: Pattern,
        text: &Text,
        start: usize,
    ) -> Result<Option<Found>, Decline> {
        let value = text.value.as_str();
        match pattern {
            Pattern::Backtick => Ok(self.backtick(value, start)),
            Pattern::Escape => Ok(self.escape(value, start)),
            Pattern::Reference { is_short, is_image } => {
                self.reference(value, start, is_short, is_image)
            }
            Pattern::Link { is_image } => self.link(value, start, is_image),
            Pattern::Autolink => Ok(self.autolink(value, start)),
            Pattern::Automail => self.automail(value, start),
            Pattern::LineBreak => Ok(self.line_break(value, start, "  \n")),
            Pattern::Html => self.html(value, start),
            Pattern::Entity => self.entity(value, start),
            Pattern::Emphasis => {
                let mut scene = Scene {
                    text: value,
                    tree: self.tree,
                    stashed: &self.stashed,
                };
                self.delimiters.find(&mut scene, start)
            }
            Pattern::Footnote => self.footnote(value, start),
            Pattern::Newline => Ok(self.line_break(value, start, "\n")),
        }
    }

    /// Replaces every placeholder in a text. What is not known becomes nothing.
    fn replace_placeholders(
        &self,
        text: &str,
        replace: impl Fn(&Stashed) -> Result<String, Decline>,
    ) -> Result<String, Decline> {
        let mut output = String::with_capacity(text.len());
        let mut start = 0;
        while let Some(found) = after(text, start).find(PREFIX) {
            let at = start + found;
            let Some((number, end)) = placeholder(text, at) else {
                output += part(text, start..at + PREFIX.len());
                start = at + PREFIX.len();
                continue;
            };
            output += part(text, start..at);
            if let Some(stashed) = lookup(&self.stashed, number) {
                output += &replace(stashed)?;
            }
            start = end;
        }
        output += after(text, start);
        Ok(output)
    }

    /// `Pattern.unescape`.
    fn unescape(&self, text: &str) -> String {
        let plain = |stashed: &Stashed| match stashed {
            Stashed::Element(id) => Ok(self.tree.inner_text(*id)),
            Stashed::Text(text) => Ok(text.clone()),
        };
        self.replace_placeholders(text, plain).unwrap_or_default()
    }
}

/// What a number in a placeholder stands for.
fn lookup<'s>(stashed: &'s [Stashed], number: &str) -> Option<&'s Stashed> {
    let index: usize = number.parse().ok()?;
    stashed
        .get(index)
        .filter(|_| format!("{index:04}") == number)
}

/// The number in the placeholder at an index, and where the placeholder ends.
fn placeholder(text: &str, at: usize) -> Option<(&str, usize)> {
    let start = at + PREFIX.len();
    let rest = after(text, start);
    let length = rest.find(|letter: char| !letter.is_ascii_digit())?;
    (length > 0 && after(rest, length).starts_with('\u{3}'))
        .then_some((part(rest, 0..length), start + length + 1))
}
