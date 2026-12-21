//! The passes that look for one kind of group each.

use crate::kind::Kind;
use crate::stop::Stop;
use crate::tree::{Class, Id, ROOT, Tree};
use crate::word::Word;

/// Deeper trees go to the original code, which has a recursion limit.
const DEEPEST: usize = 400;

/// Run a pass on every group, innermost first. Groups of the class `skip` are left alone.
pub fn each(
    tree: &mut Tree<'_>,
    list: Id,
    skip: Option<Class>,
    pass: fn(&mut Tree<'_>, Id) -> Result<(), Stop>,
    depth: usize,
) -> Result<(), Stop> {
    if depth > DEEPEST {
        return Err(Stop::Decline);
    }
    let mut index = 0;
    while let Some(id) = tree.child(list, index) {
        if tree.is_group(id) && Some(tree.node(id).class) != skip {
            each(tree, id, skip, pass, depth + 1)?;
        }
        index += 1;
    }
    pass(tree, list)
}

/// Group neighbouring comments and the line breaks after them. The statement has no other groups yet.
pub fn comments(tree: &mut Tree<'_>) {
    let is_comment = |tree: &Tree<'_>, id: Id| tree.node(id).kind.is_comment();
    let is_inside =
        |tree: &Tree<'_>, id: Id| is_comment(tree, id) || tree.node(id).kind == Kind::Newline;
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(start) = tree.find(ROOT, from, is_comment) {
        let Some(end) = tree.find(ROOT, start, |tree, id| !is_inside(tree, id)) else {
            break;
        };
        spans.push(start..end);
        from = end;
    }
    tree.group_spans(Class::Comment, &spans);
}

/// `OVER (...)` and `OVER name`
pub fn over(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    let mut from = 0;
    while let Some(index) = tree.find(list, from, |tree, id| tree.is_keyword(id, Word::Over)) {
        if let Some(next) = tree.next(list, index + 1) {
            let node = tree.child(list, next).map(|id| tree.node(id));
            if node.is_some_and(|node| node.class == Class::Parenthesis || node.kind.is_name()) {
                tree.group(list, Class::Over, (index, next), false)?;
            }
        }
        from = index + 1;
    }
    Ok(())
}

/// `name(...)`, but not in `CREATE TABLE name (...)`.
pub fn functions(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    let has = |word| {
        let mut children = tree.children(list).iter();
        children.any(|&id| tree.node(id).word == word)
    };
    if has(Word::Create) && has(Word::Table) && !has(Word::As) {
        return Ok(());
    }
    let class_at = |tree: &Tree<'_>, index| {
        let id = tree.child(list, index)?;
        Some(tree.node(id).class)
    };
    let mut from = 0;
    while let Some(index) = tree.find(list, from, |tree, id| tree.node(id).kind.is_name()) {
        if let Some(next) = tree.next(list, index + 1)
            && class_at(tree, next) == Some(Class::Parenthesis)
        {
            let window = tree
                .next(list, next + 1)
                .filter(|&index| class_at(tree, index) == Some(Class::Over));
            tree.group(
                list,
                Class::Function,
                (index, window.unwrap_or(next)),
                false,
            )?;
        }
        from = index + 1;
    }
    Ok(())
}

fn ends_where(tree: &Tree<'_>, id: Id) -> bool {
    use Word::{All, Except, GroupBy, Having, Intersect, Into, Limit, OrderBy, Returning, Union};
    let node = tree.node(id);
    node.kind == Kind::Keyword
        && matches!(
            node.word,
            OrderBy
                | GroupBy
                | Limit
                | Union
                | All
                | Except
                | Intersect
                | Having
                | Returning
                | Into
        )
}

/// `WHERE ...`
pub fn wheres(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    let mut from = 0;
    while let Some(index) = tree.find(list, from, |tree, id| tree.is_keyword(id, Word::Where)) {
        let node = tree.node(list);
        let closed = matches!(node.class, Class::Parenthesis | Class::SquareBrackets);
        let end = tree
            .find(list, index + 1, ends_where)
            .unwrap_or(node.children.len() - usize::from(closed));
        tree.group(list, Class::Where, (index, end - 1), false)?;
        from = index + 1;
    }
    Ok(())
}

/// Every plain name.
pub fn identifiers(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    let mut from = 0;
    while let Some(index) = tree.find(list, from, |tree, id| {
        matches!(tree.node(id).kind, Kind::Symbol | Kind::Name)
    }) {
        tree.group(list, Class::Identifier, (index, index), false)?;
        from = index + 1;
    }
    Ok(())
}

/// `name ASC`
pub fn order(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    let mut from = 0;
    while let Some(index) = tree.find(list, from, |tree, id| tree.node(id).kind == Kind::Order) {
        from = index + 1;
        if let Some(previous) = tree.previous(list, index) {
            let node = tree.child(list, previous).map(|id| tree.node(id));
            if node.is_some_and(|node| node.class == Class::Identifier || node.kind.is_number()) {
                tree.group(list, Class::Identifier, (previous, index), false)?;
                from = previous + 1;
            }
        }
    }
    Ok(())
}

/// `(...) alias`
pub fn aliased(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    let can_have_alias = |tree: &Tree<'_>, id: Id| {
        use Class::{Case, Comparison, Function, Identifier, Operation, Parenthesis};
        let node = tree.node(id);
        node.kind.is_number()
            || matches!(
                node.class,
                Parenthesis | Function | Case | Identifier | Operation | Comparison
            )
    };
    let mut from = 0;
    while let Some(index) = tree.find(list, from, can_have_alias) {
        if let Some(next) = tree.next(list, index + 1) {
            let class = tree.child(list, next).map(|id| tree.node(id).class);
            if class == Some(Class::Identifier) {
                tree.group(list, Class::Identifier, (index, next), true)?;
            }
        }
        from = index + 1;
    }
    Ok(())
}

/// Move comments into the group before them.
pub fn trailing_comments(tree: &mut Tree<'_>, list: Id) -> Result<(), Stop> {
    let mut from = 0;
    while let Some(index) = tree.find(list, from, |tree, id| tree.node(id).class == Class::Comment)
    {
        from = index + 1;
        if let Some(previous) = tree.previous(list, index) {
            let class = tree
                .child(list, previous)
                .map_or(Class::Token, |id| tree.node(id).class);
            if class != Class::Token {
                tree.group(list, class, (previous, index), true)?;
                from = previous + 1;
            }
        }
    }
    Ok(())
}

/// `VALUES (...), (...)`
pub fn values(tree: &mut Tree<'_>) -> Result<(), Stop> {
    let start = tree.find(ROOT, 0, |tree, id| tree.is_keyword(id, Word::Values));
    let children = tree.children(ROOT);
    let end = children
        .iter()
        .rposition(|&id| tree.node(id).class == Class::Parenthesis);
    match start.zip(end) {
        Some((start, end)) if end > start => {
            tree.group(ROOT, Class::Values, (start, end), true)?;
        }
        _ => {}
    }
    Ok(())
}
