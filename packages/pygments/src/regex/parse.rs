//! Reads the source of a pattern the way Python's `re` does.
//!
//! Anything rare, invalid or deprecated gives None. Python's `re` then compiles the pattern, or raises its usual error.

mod escape;
mod group;
mod set;

use std::cell::{Cell, OnceCell};
use std::collections::HashMap;
use std::sync::Arc;

use pyo3::prelude::*;

use super::node::{At, Node, Pattern, Repeat};
use super::set::{IGNORE_CASE, Oracle, Set, Wide, ascii_range};

const MULTILINE: i32 = 8;
const DOTALL: i32 = 16;
const UNICODE: i32 = 32;
const VERBOSE: i32 = 64;
const KNOWN_FLAGS: i32 = IGNORE_CASE | MULTILINE | DOTALL | UNICODE | VERBOSE;

const DEEPEST: usize = 50;
const LONGEST_NUMBER: usize = 9;

/// Letters that also match a character outside ASCII when the case is ignored.
const SPECIAL_LETTERS: [char; 3] = ['i', 'k', 's'];

struct Parser<'a> {
    source: &'a str,
    at: usize,
    flags: i32,
    groups: usize,
    names: HashMap<&'a str, usize>,
    open: Vec<usize>,
    depth: usize,
    /// The number of groups before the look behind that is being read.
    groups_before_look: Option<usize>,
    /// Whether groups inside of a negative look keep their matches, as they do before Python 3.12.
    has_leaks: bool,
    /// An error while Python was asked about a character.
    error: Cell<Option<PyErr>>,
    /// The sets for the special letters, once they are needed.
    special: [OnceCell<Arc<Oracle>>; SPECIAL_LETTERS.len()],
}

impl Pattern {
    /// Parse a pattern, or return None if only `re` supports it.
    pub fn parse(py: Python<'_>, source: &str, flags: i32) -> PyResult<Option<Self>> {
        if flags & !KNOWN_FLAGS != 0 {
            return Ok(None);
        }
        let mut parser = Parser {
            source,
            at: 0,
            flags,
            groups: 0,
            names: HashMap::new(),
            open: Vec::new(),
            depth: 0,
            groups_before_look: None,
            has_leaks: py.version_info() < (3, 12),
            special: Default::default(),
            error: Cell::new(None),
        };
        let pattern = parser.pattern();
        parser.error.take().map_or(Ok(pattern), Err)
    }
}

impl<'a> Parser<'a> {
    fn pattern(&mut self) -> Option<Pattern> {
        self.global_flags()?;
        let root = self.either()?;
        let groups = self.groups;
        self.is_done().then_some(Pattern { root, groups })
    }

    fn ascii_of(&self, oracle: &Oracle) -> u128 {
        oracle.ascii().unwrap_or_else(|error| {
            self.error.set(Some(error));
            0
        })
    }

    fn has(&self, flag: i32) -> bool {
        self.flags & flag != 0
    }

    fn is_done(&self) -> bool {
        self.at >= self.source.len()
    }

    fn rest(&self) -> &'a str {
        self.source.get(self.at..).unwrap_or_default()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.at += ch.len_utf8();
        Some(ch)
    }

    fn take(&mut self, text: &str) -> bool {
        let found = self.rest().starts_with(text);
        if found {
            self.at += text.len();
        }
        found
    }

    fn take_while(&mut self, longest: usize, test: impl Fn(char) -> bool) -> &'a str {
        let rest = self.rest();
        let end = rest
            .char_indices()
            .take(longest)
            .take_while(|(_, ch)| test(*ch))
            .last()
            .map_or(0, |(at, ch)| at + ch.len_utf8());
        self.at += end;
        rest.get(..end).unwrap_or_default()
    }

    /// Moves behind `end` and tells whether it was there. A backslash hides the next character.
    fn skip_comment(&mut self, end: char) -> Option<bool> {
        while let Some(ch) = self.next() {
            if ch == end {
                return Some(true);
            }
            if ch == '\\' {
                self.next()?;
            }
        }
        Some(false)
    }

    fn either(&mut self) -> Option<Node> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return None;
        }
        let mut nodes = vec![self.join()?];
        while self.take("|") {
            nodes.push(self.join()?);
        }
        self.depth -= 1;
        Some(match nodes.len() {
            1 => nodes.pop()?,
            _ => either_of(nodes),
        })
    }

    fn join(&mut self) -> Option<Node> {
        let mut nodes = Vec::new();
        while !matches!(self.peek(), None | Some('|' | ')')) {
            let ch = self.next()?;
            let node = match ch {
                ' ' | '\t'..='\r' if self.has(VERBOSE) => continue,
                '#' if self.has(VERBOSE) => {
                    self.skip_comment('\n')?;
                    continue;
                }
                '*' | '+' | '?' => {
                    let node = self.repeat(ch, nodes.pop()?)?;
                    nodes.push(node);
                    continue;
                }
                '{' => match self.counts()? {
                    Some((min, max)) => {
                        let node = self.repeated(nodes.pop()?, min, max)?;
                        nodes.push(node);
                        continue;
                    }
                    None => self.literal(ch),
                },
                '\\' => self.escape()?,
                '[' => self.set()?,
                '(' => match self.group()? {
                    Some(node) => node,
                    None => continue,
                },
                '.' => self.dot(),
                '^' if self.has(MULTILINE) => Node::At(At::LineStart),
                '^' => Node::At(At::Start),
                '$' if self.has(MULTILINE) => Node::At(At::LineEnd),
                '$' => Node::At(At::EndOrLastBreak),
                _ => self.literal(ch),
            };
            nodes.push(node);
        }
        Some(match nodes.len() {
            1 => nodes.pop()?,
            _ => Node::Join(nodes),
        })
    }

    fn repeat(&mut self, sign: char, node: Node) -> Option<Node> {
        match sign {
            '*' => self.repeated(node, 0, None),
            '+' => self.repeated(node, 1, None),
            _ => self.repeated(node, 0, Some(1)),
        }
    }

    fn repeated(&mut self, node: Node, min: usize, max: Option<usize>) -> Option<Node> {
        let lazy = self.take("?");
        let is_simple = min <= 1 && max.is_none_or(|max| max <= 1);
        let is_possessive = self.peek() == Some('+');
        if matches!(node, Node::At(_) | Node::Repeat(_))
            || is_possessive
            || node.can_be_empty() && (lazy || !is_simple)
        {
            return None;
        }
        Some(Node::Repeat(Box::new(Repeat {
            node,
            min,
            max,
            lazy,
        })))
    }

    /// The numbers in `{2,5}`, or None inside if the brace is just a character.
    #[expect(clippy::option_option, reason = "the outer one refuses the pattern")]
    fn counts(&mut self) -> Option<Option<(usize, Option<usize>)>> {
        let start = self.at;
        let is_digit = |ch: char| ch.is_ascii_digit();
        let min = self.take_while(usize::MAX, is_digit);
        let has_comma = self.take(",");
        let max = if has_comma {
            self.take_while(usize::MAX, is_digit)
        } else {
            min
        };
        if !self.take("}") || (min.is_empty() && !has_comma) {
            self.at = start;
            return Some(None);
        }
        if min.len().max(max.len()) > LONGEST_NUMBER {
            return None;
        }
        let number = |digits: &str| digits.parse::<usize>().ok();
        let (min, max) = (number(min).unwrap_or(0), number(max));
        max.is_none_or(|max| max >= min).then_some(Some((min, max)))
    }

    fn dot(&self) -> Node {
        let ascii = if self.has(DOTALL) {
            u128::MAX
        } else {
            !ascii_range('\n', '\n')
        };
        Node::Set(Set {
            ascii,
            wide: Wide::All,
        })
    }

    fn literal(&self, ch: char) -> Node {
        if !self.has(IGNORE_CASE) || ch.is_ascii() && !ch.is_ascii_alphabetic() {
            return Node::Char(ch);
        }
        let ask = |ch| Oracle::new(&format!("\\U{:08x}", u32::from(ch)), IGNORE_CASE);
        if !ch.is_ascii() {
            let oracle = ask(ch);
            return Node::Set(Set {
                ascii: self.ascii_of(&oracle),
                wide: Wide::Ask(oracle),
            });
        }
        let (lower, upper) = (ch.to_ascii_lowercase(), ch.to_ascii_uppercase());
        Node::Set(Set {
            ascii: ascii_range(lower, lower) | ascii_range(upper, upper),
            wide: match SPECIAL_LETTERS.iter().position(|&letter| letter == lower) {
                Some(index) => Wide::Ask(self.special[index].get_or_init(|| ask(lower)).clone()),
                None => Wide::None,
            },
        })
    }
}

/// Several choices, or one set if each choice is one character.
fn either_of(nodes: Vec<Node>) -> Node {
    let set = |node: &Node| match node {
        Node::Set(set) => Some(set.clone()),
        Node::Char(ch) if ch.is_ascii() => Some(Set::one(*ch)),
        Node::Char(ch) => Some(Set {
            ascii: 0,
            wide: Wide::Ask(Oracle::new(&format!("\\U{:08x}", u32::from(*ch)), 0)),
        }),
        _ => None,
    };
    match nodes.iter().map(set).collect::<Option<Vec<_>>>() {
        Some(sets) => Node::Set(Set::any(&sets)),
        None => Node::Either(nodes),
    }
}
