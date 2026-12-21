//! Finds the keywords that get a line of their own.

use crate::stop::Stop;
use crate::tree::{Id, Tree};
use crate::word::Word;

/// Longer chains of `BETWEEN` go to the original code, which has a recursion limit.
const MOST_BETWEEN: usize = 50;

/// The next keyword that fits, from `from` on. `BETWEEN x AND y` counts as one.
pub fn next_keyword(
    tree: &Tree<'_>,
    list: Id,
    from: usize,
    fits: fn(&Tree<'_>, Id) -> bool,
) -> Result<Option<usize>, Stop> {
    search(tree, list, from, fits, 0)
}

fn search(
    tree: &Tree<'_>,
    list: Id,
    from: usize,
    fits: fn(&Tree<'_>, Id) -> bool,
    depth: usize,
) -> Result<Option<usize>, Stop> {
    if depth > MOST_BETWEEN {
        return Err(Stop::Decline);
    }
    let mut found = tree.find(list, from, fits);
    for word in [Word::Between, Word::And] {
        let id = found.and_then(|index| tree.child(list, index));
        match found.filter(|_| id.is_some_and(|id| tree.is_keyword(id, word))) {
            Some(index) => found = search(tree, list, index + 1, fits, depth + 1)?,
            None => break,
        }
    }
    Ok(found)
}
