//! The branches of a `CASE` group.

use crate::kind::Kind;
use crate::tree::{Id, Tree};
use crate::word::Word;

/// The tokens of the condition, which is None for `ELSE`, and those of the value.
pub type Branch = (Option<Vec<Id>>, Vec<Id>);

/// What `Case.get_cases` returns.
pub fn branches(tree: &Tree<'_>, list: Id, skip_spaces: bool) -> Vec<Branch> {
    let mut found: Vec<Branch> = Vec::new();
    let mut in_condition = Some(true);
    for &id in tree.children(list) {
        let node = tree.node(id);
        let word = if node.kind == Kind::Keyword {
            node.word
        } else {
            Word::Other
        };
        match word {
            Word::Case => continue,
            _ if skip_spaces && tree.is_space(id) => continue,
            Word::When => {
                found.push((Some(Vec::new()), Vec::new()));
                in_condition = Some(true);
            }
            Word::Then => in_condition = Some(false),
            Word::Else => {
                found.push((None, Vec::new()));
                in_condition = Some(false);
            }
            Word::End => in_condition = None,
            _ => {}
        }
        if in_condition.is_some() && found.is_empty() {
            found.push((Some(Vec::new()), Vec::new()));
        }
        match (in_condition, found.last_mut()) {
            (Some(true), Some((Some(condition), _))) => condition.push(id),
            (Some(false), Some((_, value))) => value.push(id),
            _ => {}
        }
    }
    found
}
