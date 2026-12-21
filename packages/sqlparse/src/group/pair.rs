//! The two general ways of grouping: tokens between delimiters, and tokens joined by a token in the middle.

use super::Limits;
use super::rule::{Rule, Span, closes, opens};
use crate::stop::Stop;
use crate::tree::{Class, Id, Tree};

/// Group everything between an opening and a closing token.
pub fn enclosed(
    tree: &mut Tree<'_>,
    list: Id,
    class: Class,
    limits: Limits,
    depth: usize,
) -> Result<(), Stop> {
    limits.check(tree, list, depth)?;
    let mut open = Vec::new();
    let mut removed = 0;
    for (index, id) in tree.children(list).to_vec().into_iter().enumerate() {
        let index = index - removed;
        if tree.is_group(id) && tree.node(id).class != class {
            enclosed(tree, id, class, limits, depth + 1)?;
        } else if opens(tree, id, class) {
            open.push(index);
        } else if closes(tree, id, class)
            && let Some(start) = open.pop()
        {
            tree.group(list, class, (start, index), false)?;
            removed += index - start;
        }
    }
    Ok(())
}

/// Group tokens on both sides of a token, such as `x < y`.
///
/// `previous` may be a token that is already inside the group at its index. The original works that way too.
pub fn joined(
    tree: &mut Tree<'_>,
    list: Id,
    rule: &Rule,
    limits: Limits,
    depth: usize,
) -> Result<(), Stop> {
    limits.check(tree, list, depth)?;
    let mut removed = 0;
    let mut previous: Option<(usize, Id)> = None;
    for (index, id) in tree.children(list).to_vec().into_iter().enumerate() {
        let Some(index) = index.checked_sub(removed) else {
            continue;
        };
        if tree.is_space(id) {
            continue;
        }
        if rule.recurse && tree.is_group(id) && tree.node(id).class != rule.class {
            joined(tree, id, rule, limits, depth + 1)?;
        }
        if (rule.middle)(tree, id)
            && let Some((start, before)) = previous
            && let Some((from, to)) = span(tree, list, rule, (start, before), index)?
        {
            let group = tree.group(list, rule.class, (from, to), rule.extend)?;
            removed += to - from;
            previous = Some((from, group));
            continue;
        }
        previous = Some((index, id));
    }
    Ok(())
}

/// The tokens to group, or None if the tokens on either side do not fit.
fn span(
    tree: &mut Tree<'_>,
    list: Id,
    rule: &Rule,
    (start, before): (usize, Id),
    middle: usize,
) -> Result<Option<(usize, usize)>, Stop> {
    let next = tree.next(list, middle + 1);
    let after = next.and_then(|index| tree.child(list, index));
    if !(rule.before)(tree, before)
        || !(rule.after)(tree, after)
        || tree.is_delimiter(list, before)
        || after.is_some_and(|after| tree.is_delimiter(list, after))
    {
        return Ok(None);
    }
    let (from, to) = match rule.span {
        Span::All => (Some(start), next),
        Span::FromMiddle => (Some(middle), next),
        Span::ToMiddle => (Some(start), Some(middle)),
        Span::Custom(choose) => (Some(start), choose(tree, list, middle, next)),
    };
    let (from, to) = from.zip(to).ok_or(Stop::Decline)?;
    if to < from {
        return Err(Stop::Decline);
    }
    Ok(Some((from, to)))
}
