//! `use_space_around_operators`

use crate::kind::Kind;
use crate::stop::Stop;
use crate::tree::{Id, Tree};

/// Put a space on both sides of every operator.
pub fn space_operators(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    for id in tree.groups(list) {
        space_operators(tree, id)?;
    }
    let is_operator =
        |tree: &Tree<'_>, id: Id| matches!(tree.node(id).kind, Kind::Operator | Kind::Comparison);
    let needs_space = |tree: &Tree<'_>, index: usize| {
        let id = tree.child(list, index);
        id.is_some_and(|id| tree.node(id).kind != Kind::Whitespace)
    };
    let mut from = 0;
    while let Some(mut index) = tree.find(list, from, is_operator) {
        if needs_space(tree, index + 1) {
            let space = tree.make(Kind::Whitespace, " ")?;
            tree.insert_after(list, index, space);
        }
        if index > 0 && needs_space(tree, index - 1) {
            let space = tree.make(Kind::Whitespace, " ")?;
            tree.insert(list, index, space);
            index += 1;
        }
        from = index + 1;
    }
    Ok(())
}
