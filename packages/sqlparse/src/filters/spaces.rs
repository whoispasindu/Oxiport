//! `strip_whitespace`

use crate::stop::Stop;
use crate::tree::{Class, Id, ROOT, Tree};

/// Reduce whitespace to single spaces and remove it where it is not needed.
pub fn strip_spaces(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    for id in tree.groups(list) {
        strip_spaces(tree, id)?;
    }
    match tree.node(list).class {
        Class::IdentifierList => strip_before_commas(tree, list),
        Class::Parenthesis => strip_inside_brackets(tree, list)?,
        _ => {}
    }
    single_spaces(tree, list);
    let last = tree.children(list).last();
    if list == ROOT && last.is_some_and(|&id| tree.is_space(id)) {
        tree.change(list, |node| {
            node.children.pop();
        });
    }
    Ok(())
}

fn single_spaces(tree: &mut Tree<'_>, list: Id) {
    let mut keep = false;
    for id in tree.children(list).to_vec() {
        let is_space = tree.is_space(id);
        if is_space {
            tree.set_space(id, keep);
        }
        keep = !is_space;
    }
}

fn strip_before_commas(tree: &mut Tree<'_>, list: Id) {
    let old = tree.children(list).to_vec();
    let mut children = Vec::with_capacity(old.len());
    for id in old {
        if tree.is_mark(id, ",") && children.last().is_some_and(|&last| tree.is_space(last)) {
            children.pop();
        }
        children.push(id);
    }
    tree.change(list, |node| node.children = children);
}

fn strip_inside_brackets(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    let children = tree.children(list);
    let [first, inside @ .., last] = children else {
        return Ok(());
    };
    if !tree.is_mark(*first, "(") || !tree.is_mark(*last, ")") {
        return Ok(());
    }
    let is_kept = |id: &Id| !tree.is_space(*id);
    let start = inside.iter().position(is_kept).unwrap_or(inside.len());
    let end = inside
        .iter()
        .rposition(is_kept)
        .map_or(start, |index| index + 1);
    let inside = inside.get(start..end).unwrap_or_default();
    let mut kept = vec![*first];
    kept.extend(inside);
    kept.push(*last);
    let group = inside.last().copied().filter(|&id| tree.is_group(id));
    tree.change(list, |node| node.children = kept);
    group.map_or(Ok(()), |id| strip_end(tree, id))
}

fn strip_end(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    let children = tree.children(list).iter();
    let last = children
        .clone()
        .rposition(|&id| !tree.is_space(id))
        .ok_or(Stop::Decline)?;
    tree.change(list, |node| node.children.truncate(last + 1));
    Ok(())
}
