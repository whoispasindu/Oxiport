//! A pattern as a tree.

use super::bytes::FirstBytes;
use super::first::first_bytes;
use super::set::Set;

/// A parsed pattern.
pub struct Pattern {
    pub root: Node,
    pub groups: usize,
}

/// A part of a pattern.
pub enum Node {
    Char(char),
    Set(Set),
    Join(Vec<Node>),
    Either(Vec<Node>),
    Repeat(Box<Repeat>),
    Group(usize, Box<Node>),
    /// The text of an earlier group.
    Same {
        group: usize,
        any_case: bool,
    },
    Look(Box<Look>),
    At(At),
}

/// A part that is repeated.
pub struct Repeat {
    pub node: Node,
    pub min: usize,
    pub max: Option<usize>,
    pub lazy: bool,
}

/// A part that has to match, or not, without using up any text.
pub struct Look {
    pub node: Node,
    pub negate: bool,
    /// How many characters to go back first.
    pub back: usize,
}

/// A position in the text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum At {
    Start,
    End,
    EndOrLastBreak,
    LineStart,
    LineEnd,
    WordEdge,
    WordInside,
}

impl Pattern {
    /// The bytes that a match can start with.
    pub fn first_bytes(&self) -> FirstBytes {
        first_bytes(&self.root, FirstBytes::ANY)
    }
}

impl Node {
    /// Whether the part can match without using up any text.
    pub fn can_be_empty(&self) -> bool {
        match self {
            Self::Char(_) | Self::Set(_) => false,
            Self::Join(nodes) => nodes.iter().all(Self::can_be_empty),
            Self::Either(nodes) => nodes.iter().any(Self::can_be_empty),
            Self::Repeat(repeat) => repeat.min == 0 || repeat.node.can_be_empty(),
            Self::Group(_, node) => node.can_be_empty(),
            Self::Same { .. } | Self::Look(_) | Self::At(_) => true,
        }
    }

    /// The number of characters that the part matches, if it is always the same.
    pub fn width(&self) -> Option<usize> {
        match self {
            Self::Char(_) | Self::Set(_) => Some(1),
            Self::Join(nodes) => nodes.iter().map(Self::width).sum(),
            Self::Either(nodes) => {
                let mut widths = nodes.iter().map(Self::width);
                let first = widths.next()??;
                widths.all(|width| width == Some(first)).then_some(first)
            }
            Self::Repeat(repeat) => {
                let width = repeat.node.width()?;
                (repeat.max == Some(repeat.min)).then(|| width.checked_mul(repeat.min))?
            }
            Self::Group(_, node) => node.width(),
            Self::Same { .. } => None,
            Self::Look(_) | Self::At(_) => Some(0),
        }
    }
}
