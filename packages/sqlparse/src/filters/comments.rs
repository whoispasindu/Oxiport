//! `strip_comments`

use crate::kind::Kind;
use crate::stop::Stop;
use crate::tree::{Class, Id, Tree};

/// Replace comments by a space or a line break, except hints for the database.
pub fn strip_comments(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    for id in tree.groups(list) {
        strip_comments(tree, id)?;
    }
    let mut from = 0;
    while let Some(index) = tree.find(list, from, is_comment) {
        from = index + 1;
        let comment = tree.child(list, index).ok_or(Stop::Decline)?;
        if is_hint(tree, comment) {
            continue;
        }
        let before = index
            .checked_sub(1)
            .and_then(|index| tree.child(list, index));
        let after = tree.child(list, index + 1);
        let opens = before.is_some_and(|id| tree.is_mark(id, "("));
        let is_loose = |id: Option<Id>| id.is_none_or(|id| tree.is_space(id));
        let keep_nothing = is_loose(before)
            || is_loose(after)
            || opens
            || after.is_some_and(|id| tree.is_mark(id, ")"));
        if !keep_nothing || before.is_some() && !opens {
            let space = replacement(tree, comment)?;
            tree.remove(list, index);
            tree.insert_loose(list, index, space);
        } else {
            tree.remove(list, index);
        }
        if keep_nothing {
            from = index;
        }
    }
    Ok(())
}

fn is_comment(tree: &Tree<'_>, id: Id) -> bool {
    let node = tree.node(id);
    node.class == Class::Comment || node.kind.is_comment()
}

fn is_hint(tree: &Tree<'_>, id: Id) -> bool {
    let node = tree.node(id);
    let first = node
        .children
        .first()
        .filter(|_| node.class == Class::Comment);
    node.kind.is_hint() || first.is_some_and(|&id| tree.node(id).kind.is_hint())
}

/// The line breaks at the end of the comment, or a space.
fn replacement(tree: &mut Tree<'_>, comment: Id) -> Result<Id, Stop> {
    let breaks = line_breaks(tree.value(comment)).to_owned();
    if breaks.is_empty() {
        tree.make(Kind::Whitespace, " ")
    } else {
        tree.make(Kind::Newline, &breaks)
    }
}

/// What `([\r\n]+) *$` finds.
fn line_breaks(value: &str) -> &str {
    let before_last = value.strip_suffix('\n').unwrap_or_default();
    let trimmed = before_last.trim_end_matches(' ');
    if trimmed.len() < before_last.len() && trimmed.ends_with(['\r', '\n']) {
        last_breaks(trimmed)
    } else {
        last_breaks(value.trim_end_matches(' '))
    }
}

fn last_breaks(value: &str) -> &str {
    let length = value.trim_end_matches(['\r', '\n']).len();
    value.get(length..).unwrap_or_default()
}
