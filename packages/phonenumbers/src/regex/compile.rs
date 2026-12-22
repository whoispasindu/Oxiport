//! Turning the tree of a pattern into instructions.

use super::parse::{Node, parse};
use super::set::Set;

/// The most groups that a pattern can have.
pub const MAX_GROUPS: usize = 19;
const MAX_CODE: usize = 20_000;

/// The characters with which something can start, and whether it can be empty.
#[derive(Clone, Copy, Debug)]
pub struct First {
    ascii: u128,
    beyond: bool,
    end: bool,
}

const ANYTHING: First = First {
    ascii: u128::MAX,
    beyond: true,
    end: true,
};

impl First {
    /// Whether this character, or the end of the text, can come first.
    pub fn allows(&self, next: Option<u32>) -> bool {
        match next {
            None => self.end,
            Some(code) if code < 128 => self.ascii >> code & 1 == 1,
            Some(_) => self.beyond,
        }
    }

    /// Something that can be empty can stand before any character.
    fn if_not_empty(self) -> Self {
        if self.end { ANYTHING } else { self }
    }

    fn or(self, other: Self) -> Self {
        Self {
            ascii: self.ascii | other.ascii,
            beyond: self.beyond || other.beyond,
            end: self.end || other.end,
        }
    }
}

/// One step of a match.
#[derive(Clone, Debug)]
pub enum Op {
    /// Take between `min` and `max` characters of a set.
    Take { set: Set, min: usize, max: usize },
    /// Try the branches in order.
    Branch(Box<[(First, usize)]>),
    /// Go on elsewhere.
    Jump(usize),
    /// Store the position.
    Save(usize),
    /// Check for the end of the text.
    End,
    /// The whole pattern matched.
    Done,
}

/// A compiled pattern.
#[derive(Debug)]
pub struct Regex {
    pub(super) code: Vec<Op>,
    pub(super) first: First,
    /// The number of groups.
    pub groups: usize,
}

impl Regex {
    /// Compile a pattern, or return None if it uses something that this engine does not know.
    pub fn new(pattern: &str) -> Option<Self> {
        Self::with_case(pattern, false)
    }

    /// Compile a pattern that ignores case.
    pub fn ignoring_case(pattern: &str) -> Option<Self> {
        Self::with_case(pattern, true)
    }

    fn with_case(pattern: &str, ignore_case: bool) -> Option<Self> {
        let (node, groups) = parse(pattern, ignore_case)?;
        if groups > MAX_GROUPS {
            return None;
        }
        let mut code = Vec::new();
        emit(&node, &mut code)?;
        code.push(Op::Done);
        Some(Self {
            code,
            first: first(&node).if_not_empty(),
            groups,
        })
    }
}

fn emit(node: &Node, code: &mut Vec<Op>) -> Option<()> {
    if code.len() > MAX_CODE {
        return None;
    }
    match node {
        Node::One(set) => code.push(take(set, 1, 1)),
        Node::End => code.push(Op::End),
        Node::All(parts) => {
            for part in parts {
                emit(part, code)?;
            }
        }
        Node::Any(branches) => emit_branches(branches, code)?,
        Node::Group(number, inner) => {
            code.push(Op::Save(number * 2));
            emit(inner, code)?;
            code.push(Op::Save(number * 2 + 1));
        }
        Node::Repeat(inner, min, max) => {
            let (min, max) = (*min as usize, max.map(|max| max as usize));
            if let Node::One(set) = &**inner {
                code.push(take(set, min, max.unwrap_or(usize::MAX)));
            } else {
                emit_repeat(inner, min, max, code)?;
            }
        }
    }
    Some(())
}

fn take(set: &Set, min: usize, max: usize) -> Op {
    let set = set.clone();
    Op::Take { set, min, max }
}

fn emit_branches(branches: &[Node], code: &mut Vec<Op>) -> Option<()> {
    let start = code.len();
    code.push(Op::Done);
    let mut targets = Vec::new();
    let mut jumps = Vec::new();
    for branch in branches {
        targets.push((first(branch).if_not_empty(), code.len()));
        emit(branch, code)?;
        jumps.push(code.len());
        code.push(Op::Done);
    }
    let end = code.len();
    for jump in jumps {
        *code.get_mut(jump)? = Op::Jump(end);
    }
    *code.get_mut(start)? = Op::Branch(targets.into());
    Some(())
}

fn emit_repeat(inner: &Node, min: usize, max: Option<usize>, code: &mut Vec<Op>) -> Option<()> {
    if first(inner).end {
        return None;
    }
    for _ in 0..min {
        emit(inner, code)?;
    }
    let start = code.len();
    let mut choices = Vec::new();
    for _ in 0..max.map_or(1, |max| max - min) {
        choices.push(code.len());
        code.push(Op::Done);
        emit(inner, code)?;
    }
    if max.is_none() {
        code.push(Op::Jump(start));
    }
    let end = code.len();
    for choice in choices {
        *code.get_mut(choice)? = Op::Branch([(first(inner), choice + 1), (ANYTHING, end)].into());
    }
    Some(())
}

fn first(node: &Node) -> First {
    match node {
        Node::One(set) => First {
            ascii: set.ascii,
            beyond: set.beyond_ascii(),
            end: false,
        },
        Node::End => ANYTHING,
        Node::All(parts) => {
            let mut found = First {
                ascii: 0,
                beyond: false,
                end: true,
            };
            for part in parts {
                let next = first(part);
                found.end = false;
                found = found.or(next);
                if !next.end {
                    return found;
                }
            }
            found.end = true;
            found
        }
        Node::Any(branches) => branches
            .iter()
            .map(first)
            .reduce(First::or)
            .unwrap_or(ANYTHING),
        Node::Group(_, inner) => first(inner),
        Node::Repeat(inner, 0, _) => First {
            end: true,
            ..first(inner)
        },
        Node::Repeat(inner, ..) => first(inner),
    }
}
