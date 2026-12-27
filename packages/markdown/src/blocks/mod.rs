//! `BlockParser`: turns text into elements, one block after the other.

mod admonition;
mod definitions;
mod heads;
mod lists;
mod references;
mod simple;
mod table;

use std::borrow::Cow;

pub use heads::header_tag;

use crate::doc::Doc;
use crate::text::{Decline, is_filled};
use crate::tree::{Id, Tree};

/// Deeper nesting is left to the original, whose result depends on Python's recursion limit.
const DEEPEST: usize = 40;

/// The block processors that Rust knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    Empty,
    Indent {
        is_definition: bool,
    },
    Code,
    HashHeader,
    SetextHeader,
    Line,
    List {
        is_ordered: bool,
        is_sane: bool,
    },
    Quote,
    /// With the extension `footnotes`, names that start with `^` are no links.
    Reference {
        has_notes: bool,
    },
    Paragraph,
    Table {
        has_align: bool,
    },
    Definition,
    Admonition,
    Footnote,
    Abbreviation,
    Html,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    List,
    LooseList,
    Detabbed,
    Quote,
}

/// The blocks that wait. The next one is the last.
struct Queue<'t>(Vec<Cow<'t, str>>);

impl<'t> Queue<'t> {
    fn new(text: &'t str) -> Self {
        let mut blocks: Vec<_> = text.split("\n\n").map(Cow::Borrowed).collect();
        blocks.reverse();
        Self(blocks)
    }

    fn next(&self) -> &Cow<'t, str> {
        self.0.last().unwrap_or(&Cow::Borrowed(""))
    }

    fn take(&mut self) -> Cow<'t, str> {
        self.0.pop().unwrap_or_default()
    }

    fn push(&mut self, block: Cow<'t, str>) {
        self.0.push(block);
    }
}

/// `BlockParser`.
pub struct Parser<'a> {
    pub tree: &'a mut Tree,
    pub doc: &'a mut Doc,
    rules: &'a [Rule],
    states: Vec<State>,
    depth: usize,
    /// `OListProcessor.STARTSWITH`.
    pub start: String,
}

impl<'a> Parser<'a> {
    pub fn new(tree: &'a mut Tree, doc: &'a mut Doc, rules: &'a [Rule], start: String) -> Self {
        Self {
            tree,
            doc,
            rules,
            states: Vec::new(),
            depth: 0,
            start,
        }
    }

    /// `parseChunk`.
    pub fn parse(&mut self, parent: Id, text: &str) -> Result<(), Decline> {
        self.parse_blocks(parent, Queue::new(text))
    }

    /// `parseBlocks` with one block.
    fn parse_block(&mut self, parent: Id, block: &str) -> Result<(), Decline> {
        self.parse_blocks(parent, Queue(vec![Cow::Borrowed(block)]))
    }

    fn parse_blocks(&mut self, parent: Id, mut blocks: Queue<'_>) -> Result<(), Decline> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(Decline);
        }
        while !blocks.0.is_empty() {
            let rules = self.rules;
            for &rule in rules {
                if self.apply(rule, parent, &mut blocks)? {
                    break;
                }
            }
        }
        self.depth -= 1;
        Ok(())
    }

    /// Whether the rule was the right one for the next block.
    fn apply(&mut self, rule: Rule, parent: Id, blocks: &mut Queue<'_>) -> Result<bool, Decline> {
        match rule {
            Rule::Empty => Ok(self.empty(parent, blocks)),
            Rule::Indent { is_definition } => self.indent(parent, blocks, is_definition),
            Rule::Code => Ok(self.code(parent, blocks)),
            Rule::HashHeader => self.hash_header(parent, blocks),
            Rule::SetextHeader => Ok(self.setext_header(parent, blocks)),
            Rule::Line => self.line(parent, blocks),
            Rule::List {
                is_ordered,
                is_sane,
            } => self.list(parent, blocks, is_ordered, is_sane),
            Rule::Quote => self.quote(parent, blocks),
            Rule::Reference { has_notes } => self.reference(blocks, has_notes),
            Rule::Paragraph => Ok(self.paragraph(parent, blocks)),
            Rule::Table { has_align } => Ok(self.table(parent, blocks, has_align)),
            Rule::Definition => self.definition(parent, blocks),
            Rule::Admonition => self.admonition(parent, blocks),
            Rule::Footnote => Ok(self.footnote(blocks)),
            Rule::Abbreviation => Ok(self.abbreviation(blocks)),
            Rule::Html => Ok(false),
        }
    }

    fn is_state(&self, state: State) -> bool {
        self.states.last() == Some(&state)
    }

    /// Runs `work` inside a state.
    fn within(
        &mut self,
        state: State,
        work: impl FnOnce(&mut Self) -> Result<(), Decline>,
    ) -> Result<(), Decline> {
        self.states.push(state);
        work(self)?;
        self.states.pop();
        Ok(())
    }

    fn is_last_of(&self, parent: Id, tags: &[&str]) -> bool {
        self.tree
            .last(parent)
            .is_some_and(|last| tags.contains(&self.tree.tag(last)))
    }
}

/// How many spaces a text starts with.
fn spaces(text: &str) -> usize {
    crate::text::run_of(text, 0, b' ')
}

/// `BlockProcessor.detab`: the first lines without one level of indentation, and where the rest starts.
fn detab(text: &str, width: usize) -> (String, Option<usize>) {
    let mut found = String::with_capacity(text.len());
    let mut at = 0;
    for (index, line) in text.split('\n').enumerate() {
        let kept = if spaces(line) >= width {
            &line[width..]
        } else if is_filled(line) {
            return (found, Some(at));
        } else {
            ""
        };
        if index > 0 {
            found.push('\n');
        }
        found += kept;
        at += line.len() + 1;
    }
    (found, None)
}

/// `BlockProcessor.looseDetab`: removes the indentation from the lines that have it.
fn loose_detab(text: &str, width: usize) -> String {
    let mut found = String::with_capacity(text.len());
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            found.push('\n');
        }
        found += if spaces(line) >= width {
            &line[width..]
        } else {
            line
        };
    }
    found
}
