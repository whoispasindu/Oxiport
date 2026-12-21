//! A statement as a tree of tokens and groups.

use std::ops::Range;

use crate::chars::is_space;
use crate::kind::Kind;
use crate::lex::Token;
use crate::stop::Stop;
use crate::word::Word;

/// The index of a node.
pub type Id = usize;

/// The statement itself.
pub const ROOT: Id = 0;

/// Inserted text may not grow beyond this many bytes.
pub const MOST_ADDED: usize = 1 << 28;

/// The Python class of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// A single token.
    Token,
    Statement,
    Identifier,
    IdentifierList,
    TypedLiteral,
    Parenthesis,
    SquareBrackets,
    Assignment,
    If,
    For,
    Comparison,
    Comment,
    Where,
    Over,
    Case,
    Function,
    Begin,
    Operation,
    Values,
}

impl Class {
    /// Whether the first and last token of the group are its delimiters.
    fn is_delimited(self) -> bool {
        use Class::{Begin, Case, For, If, Parenthesis, SquareBrackets};
        matches!(self, Parenthesis | SquareBrackets | Case | If | For | Begin)
    }
}

/// A token or a group.
#[derive(Debug)]
pub struct Node {
    /// Where the value starts.
    pub start: usize,
    /// Where the value ends. The value of a group is not updated when its tokens change, as in Python.
    pub end: usize,
    /// Where the `normalized` value of a group ends. In Python it stays the same when the group is extended.
    pub first_end: usize,
    /// The token type.
    pub kind: Kind,
    /// The word that a token holds.
    pub word: Word,
    /// The Python class.
    pub class: Class,
    /// The group that holds this node.
    pub parent: Option<Id>,
    /// The tokens of a group.
    pub children: Vec<Id>,
}

/// All nodes of a statement and the text they point to.
pub struct Tree<'a> {
    source: &'a str,
    added: String,
    ascii: bool,
    nodes: Vec<Node>,
}

const MISSING: Node = Node {
    start: 0,
    end: 0,
    first_end: 0,
    kind: Kind::Group,
    word: Word::Other,
    class: Class::Token,
    parent: None,
    children: Vec::new(),
};

static NOTHING: Node = MISSING;

impl<'a> Tree<'a> {
    /// Make a statement without groups.
    pub fn new(source: &'a str, tokens: &[Token]) -> Self {
        let start = tokens.first().map_or(0, |token| token.start);
        let end = tokens.last().map_or(0, |token| token.end);
        let mut nodes = Vec::with_capacity(tokens.len() * 3 / 2 + 1);
        nodes.push(Node {
            start,
            end,
            first_end: end,
            class: Class::Statement,
            children: (1..=tokens.len()).collect(),
            ..MISSING
        });
        nodes.extend(tokens.iter().map(|token| Node {
            start: token.start,
            end: token.end,
            kind: token.kind,
            word: token.word,
            parent: Some(ROOT),
            ..MISSING
        }));
        Self {
            source,
            added: " ".to_owned(),
            ascii: source.get(start..end).is_some_and(str::is_ascii),
            nodes,
        }
    }

    /// A node.
    pub fn node(&self, id: Id) -> &Node {
        self.nodes.get(id).unwrap_or(&NOTHING)
    }

    /// Change a node.
    pub fn change(&mut self, id: Id, change: impl FnOnce(&mut Node)) {
        if let Some(node) = self.nodes.get_mut(id) {
            change(node);
        }
    }

    /// The Python `value` of a node.
    pub fn value(&self, id: Id) -> &str {
        let node = self.node(id);
        self.text(node.start, node.end)
    }

    /// The Python `normalized` value of a group.
    pub fn first_value(&self, id: Id) -> &str {
        let node = self.node(id);
        self.text(node.start, node.first_end)
    }

    fn text(&self, start: usize, end: usize) -> &str {
        let base = self.source.len();
        let text = if start < base {
            self.source.get(start..end)
        } else {
            self.added.get(start - base..end - base)
        };
        text.unwrap_or_default()
    }

    /// The number of characters in the value of a node.
    pub fn len(&self, id: Id) -> usize {
        if self.ascii {
            let node = self.node(id);
            node.end - node.start
        } else {
            self.value(id).chars().count()
        }
    }

    /// The tokens of a group.
    pub fn children(&self, list: Id) -> &[Id] {
        &self.node(list).children
    }

    /// The groups directly inside a group.
    pub fn groups(&self, list: Id) -> Vec<Id> {
        let children = self.children(list).iter().copied();
        children.filter(|&id| self.is_group(id)).collect()
    }

    /// The token at an index of a group.
    pub fn child(&self, list: Id, index: usize) -> Option<Id> {
        self.children(list).get(index).copied()
    }

    /// Whether the node is a group.
    pub fn is_group(&self, id: Id) -> bool {
        self.node(id).class != Class::Token
    }

    /// Whether the node is whitespace.
    pub fn is_space(&self, id: Id) -> bool {
        self.node(id).kind.is_space()
    }

    /// Whether the node is the given keyword.
    pub fn is_keyword(&self, id: Id, word: Word) -> bool {
        let node = self.node(id);
        node.kind == Kind::Keyword && node.word == word
    }

    /// Whether the node is the given punctuation.
    pub fn is_mark(&self, id: Id, mark: &str) -> bool {
        self.node(id).kind == Kind::Punctuation && self.value(id) == mark
    }

    /// The index of the first token from `from` on that fits.
    pub fn find(&self, list: Id, from: usize, fits: impl Fn(&Self, Id) -> bool) -> Option<usize> {
        let rest = self.children(list).get(from..)?;
        let index = rest.iter().position(|&id| fits(self, id))?;
        Some(from + index)
    }

    /// The index of the first token from `from` on that is not whitespace.
    pub fn next(&self, list: Id, from: usize) -> Option<usize> {
        self.find(list, from, |tree, id| !tree.is_space(id))
    }

    /// The index of the last token before `index` that is not whitespace.
    pub fn previous(&self, list: Id, index: usize) -> Option<usize> {
        let before = self.children(list).get(..index)?;
        before.iter().rposition(|&id| !self.is_space(id))
    }

    /// The index of a token.
    pub fn index(&self, list: Id, token: Id) -> Result<usize, Stop> {
        let mut children = self.children(list).iter();
        children.position(|&id| id == token).ok_or(Stop::Decline)
    }

    /// Whether the node opens or closes the group that holds it.
    pub fn is_delimiter(&self, list: Id, id: Id) -> bool {
        let node = self.node(list);
        node.class.is_delimited()
            && (node.children.first() == Some(&id) || node.children.last() == Some(&id))
    }

    /// Put the tokens from `start` to `end` into a group. With `extend`, use the group that is already at `start`.
    pub fn group(
        &mut self,
        list: Id,
        class: Class,
        (start, end): (usize, usize),
        extend: bool,
    ) -> Result<Id, Stop> {
        let first = self.child(list, start).ok_or(Stop::Decline)?;
        if end < start || self.child(list, end).is_none() {
            return Err(Stop::Decline);
        }
        let extend = extend && self.node(first).class == class;
        let group = if extend { first } else { self.nodes.len() };
        let from = start + usize::from(extend);
        let mut moved = Vec::new();
        self.change(list, |node| {
            let keep = (!extend).then_some(group);
            moved = node.children.splice(from..=end, keep).collect();
        });
        if extend {
            self.extend_group(group, moved);
        } else {
            self.add_group(list, class, moved);
        }
        Ok(group)
    }

    fn add_group(&mut self, list: Id, class: Class, children: Vec<Id>) {
        let group = self.nodes.len();
        let start = children.first().map_or(0, |&id| self.node(id).start);
        let end = children.last().map_or(0, |&id| self.node(id).end);
        self.nodes.push(Node {
            start,
            end,
            first_end: end,
            class,
            parent: Some(list),
            ..MISSING
        });
        self.extend_group(group, children);
    }

    fn extend_group(&mut self, group: Id, children: Vec<Id>) {
        for &id in &children {
            self.change(id, |node| node.parent = Some(group));
        }
        let Some(&last) = children.last() else {
            return;
        };
        let end = self.node(last).end;
        self.change(group, |node| {
            node.children.extend(children);
            node.end = end;
        });
    }

    /// Put every span of the statement's tokens into a group of its own.
    pub fn group_spans(&mut self, class: Class, spans: &[Range<usize>]) {
        let mut old = Vec::new();
        self.change(ROOT, |node| old = std::mem::take(&mut node.children));
        let mut children = Vec::with_capacity(old.len());
        let mut done = 0;
        for span in spans {
            children.extend_from_slice(old.get(done..span.start).unwrap_or_default());
            children.push(self.nodes.len());
            let inside = old.get(span.clone()).unwrap_or_default().to_vec();
            self.add_group(ROOT, class, inside);
            done = span.end;
        }
        children.extend_from_slice(old.get(done..).unwrap_or_default());
        self.change(ROOT, |node| node.children = children);
    }

    /// Make a token with new text that belongs to no group yet.
    pub fn make(&mut self, kind: Kind, text: &str) -> Result<Id, Stop> {
        self.make_repeated(kind, text, "", 0)
    }

    /// Make a token with new text that ends with `unit` repeated a number of times.
    pub fn make_repeated(
        &mut self,
        kind: Kind,
        text: &str,
        unit: &str,
        times: usize,
    ) -> Result<Id, Stop> {
        let length = unit.len().saturating_mul(times).saturating_add(text.len());
        if self.added.len().saturating_add(length) > MOST_ADDED {
            return Err(Stop::Decline);
        }
        let start = self.source.len() + self.added.len();
        self.added.push_str(text);
        self.added.extend(std::iter::repeat_n(unit, times));
        self.nodes.push(Node {
            start,
            end: start + length,
            kind,
            ..MISSING
        });
        Ok(self.nodes.len() - 1)
    }

    /// Make the value of a whitespace token a single space, or empty.
    pub fn set_space(&mut self, id: Id, keep: bool) {
        let start = self.source.len();
        self.change(id, |node| {
            node.start = start;
            node.end = start + usize::from(keep);
        });
    }

    /// Put a token into a group.
    pub fn insert(&mut self, list: Id, index: usize, token: Id) {
        self.change(token, |node| node.parent = Some(list));
        self.insert_loose(list, index, token);
    }

    /// Put a token into a group without telling the token.
    pub fn insert_loose(&mut self, list: Id, index: usize, token: Id) {
        self.change(list, |node| {
            let index = index.min(node.children.len());
            node.children.insert(index, token);
        });
    }

    /// Put a token before the first token after `index` that is not whitespace.
    pub fn insert_after(&mut self, list: Id, index: usize, token: Id) {
        let place = self.next(list, index + 1).unwrap_or(usize::MAX);
        self.insert(list, place, token);
    }

    /// Take a token out of a group.
    pub fn remove(&mut self, list: Id, index: usize) {
        self.change(list, |node| {
            if index < node.children.len() {
                node.children.remove(index);
            }
        });
    }

    /// Add the current text of a node to `out`.
    pub fn write(&self, id: Id, out: &mut String) {
        if self.is_group(id) {
            for &child in self.children(id) {
                self.write(child, out);
            }
        } else {
            out.push_str(self.value(id));
        }
    }

    /// The first token inside a node.
    pub fn first_leaf(&self, id: Id) -> Option<Id> {
        if self.is_group(id) {
            let mut children = self.children(id).iter();
            children.find_map(|&child| self.first_leaf(child))
        } else {
            Some(id)
        }
    }

    /// The number of characters in the current text of a node.
    pub fn text_len(&self, id: Id) -> usize {
        if self.is_group(id) {
            let children = self.children(id).iter();
            children.map(|&child| self.text_len(child)).sum()
        } else {
            self.len(id)
        }
    }

    /// The last byte of the current text of a node.
    pub fn last_byte(&self, id: Id) -> Option<u8> {
        if self.is_group(id) {
            let mut children = self.children(id).iter().rev();
            children.find_map(|&child| self.last_byte(child))
        } else {
            self.value(id).bytes().next_back()
        }
    }

    /// How deep groups are nested inside a node.
    pub fn depth(&self, id: Id) -> usize {
        let groups = self.children(id).iter().filter(|&&id| self.is_group(id));
        groups.map(|&id| 1 + self.depth(id)).max().unwrap_or(0)
    }

    /// The first word in the value of a node.
    pub fn first_word_len(&self, id: Id) -> usize {
        let value = self.value(id).trim_start_matches(is_space);
        value.find(is_space).unwrap_or(value.len())
    }
}
