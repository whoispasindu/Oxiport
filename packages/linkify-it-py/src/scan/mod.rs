//! The regular expressions of the library, written by hand.
//!
//! A position is a number of characters. Every function gives what Python's `re`
//! gives: the first alternative that succeeds, and greedy repeats that step back.

pub mod classes;
mod email;
pub mod find;
mod host;
mod link;
mod merge;
mod path;
mod schema;
mod tld;
mod validate;

pub use merge::{Candidate, Name, merge};
pub use schema::Hit;
pub use tld::{TWO_LETTERS, Tlds};
pub use validate::{Kind, Validator};

use crate::stop::Watch;

/// What the patterns of one object depend on.
#[derive(Debug)]
pub struct Rules {
    /// The `---` option.
    pub dash: bool,
    /// The prefixes, in the order of the pattern.
    pub schemas: Vec<Vec<char>>,
    pub tlds: Tlds,
}

/// One text, and the memory that is used again and again while it is read.
pub struct Matcher<'a> {
    t: &'a [char],
    rules: &'a Rules,
    /// The `---` option of the pattern that is at work.
    dash: bool,
    /// Where the labels of a host start.
    starts: Vec<usize>,
    /// The TLDs at one place: their rank in the pattern, and where they end.
    ends: Vec<(u32, usize)>,
    pub watch: Watch,
}

impl<'a> Matcher<'a> {
    pub fn text(&self) -> &'a [char] {
        self.t
    }

    pub fn new(t: &'a [char], rules: &'a Rules) -> Self {
        Self {
            t,
            rules,
            dash: rules.dash,
            starts: Vec::new(),
            ends: Vec::new(),
            watch: Watch::default(),
        }
    }
}

fn at(t: &[char], i: usize) -> Option<char> {
    t.get(i).copied()
}

/// Whether the character at `i` is there and `test` likes it.
fn is_at(t: &[char], i: usize, test: impl FnOnce(char) -> bool) -> bool {
    at(t, i).is_some_and(test)
}

/// How many characters from `i` on pass `test`, but not more than `limit`.
fn run(t: &[char], i: usize, limit: usize, test: impl Fn(char) -> bool) -> usize {
    let rest = t.get(i..).unwrap_or_default();
    rest.iter().take(limit).take_while(|&&c| test(c)).count()
}
