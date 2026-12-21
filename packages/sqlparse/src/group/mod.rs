//! Puts the tokens of a statement into groups, in the same order as `engine.grouping.group`.

mod pair;
mod pass;
mod rule;

use crate::stop::Stop;
use crate::tree::{Class, ROOT, Tree};
use rule as r;

/// Limits against very large statements.
#[derive(Clone, Copy)]
pub struct Limits {
    /// `MAX_GROUPING_DEPTH`
    pub depth: Option<usize>,
    /// `MAX_GROUPING_TOKENS`
    pub tokens: usize,
}

/// Without a limit on the depth, deeper statements than this go to the original code.
const DEEPEST: usize = 100;

impl From<(Option<usize>, usize)> for Limits {
    fn from((depth, tokens): (Option<usize>, usize)) -> Self {
        Self { depth, tokens }
    }
}

impl Limits {
    fn check(self, tree: &Tree<'_>, list: usize, depth: usize) -> Result<(), Stop> {
        if depth > self.depth.unwrap_or(DEEPEST) {
            return Err(self.depth.map_or(Stop::Decline, Stop::TooDeep));
        }
        if tree.children(list).len() > self.tokens {
            return Err(Stop::TooMany(self.tokens));
        }
        Ok(())
    }
}

/// Group the tokens of a statement.
pub fn group(tree: &mut Tree<'_>, limits: Limits) -> Result<(), Stop> {
    use Class::{Begin, Case, For, Function, Identifier, If, Over, Parenthesis, SquareBrackets};
    pass::comments(tree);
    for class in [SquareBrackets, Parenthesis, Case, If, For, Begin] {
        pair::enclosed(tree, ROOT, class, limits, 0)?;
    }
    pass::each(tree, ROOT, Some(Over), pass::over, 0)?;
    pass::each(tree, ROOT, Some(Function), pass::functions, 0)?;
    pass::each(tree, ROOT, Some(Class::Where), pass::wheres, 0)?;
    pair::joined(tree, ROOT, &r::PERIOD, limits, 0)?;
    pair::joined(tree, ROOT, &r::ARRAYS, limits, 0)?;
    pass::each(tree, ROOT, Some(Identifier), pass::identifiers, 0)?;
    pass::each(tree, ROOT, Some(Identifier), pass::order, 0)?;
    for rule in [
        &r::TYPECASTS,
        &r::TIME_ZONE_CASTS,
        &r::TYPED_LITERALS,
        &r::LONGER_TYPED_LITERALS,
        &r::OPERATORS,
        &r::COMPARISONS,
        &r::ALIASES,
    ] {
        pair::joined(tree, ROOT, rule, limits, 0)?;
    }
    pass::each(tree, ROOT, None, pass::aliased, 0)?;
    pair::joined(tree, ROOT, &r::ASSIGNMENTS, limits, 0)?;
    pass::each(tree, ROOT, None, pass::trailing_comments, 0)?;
    pair::joined(tree, ROOT, &r::IDENTIFIER_LISTS, limits, 0)?;
    pass::values(tree)
}
