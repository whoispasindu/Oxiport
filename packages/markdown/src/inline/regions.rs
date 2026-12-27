//! The elements for pairs of `*` and `_`.

use super::runs::Scene;
use crate::text::{ETX, STX, part};
use crate::tree::{Id, Text, Tree};

/// Text between two runs that belong together: `a..b` opens it, `c..d` closes it.
#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub a: usize,
    pub b: usize,
    pub c: usize,
    pub d: usize,
    pub size: usize,
}

/// `_build_element`: the element of the first region, with all others inside it.
///
/// `next` is the region after them. The letters are those that no longer mean anything in the texts.
pub fn build(
    scene: &mut Scene<'_>,
    regions: &[Region],
    next: Option<&Region>,
    letters: &[char],
) -> Id {
    let text = scene.text;
    let tree = &mut *scene.tree;
    let literal = |from, to| Text::plain(escape(part(text, from..to), letters));
    let mut outer: Vec<(Id, Region)> = Vec::new();
    let mut last: Option<(Id, Region)> = None;
    for (index, region) in regions.iter().enumerate() {
        let id = tree.make(if region.size == 2 { "strong" } else { "em" });
        if let Some((mut before, mut previous)) = last {
            if tree[before].text.is_none() {
                tree[before].text = literal(previous.b, previous.c.min(region.a));
            }
            while outer.len() > 1
                && let Some((parent, around)) = outer.pop_if(|(_, around)| region.a >= around.d)
            {
                if before != parent && tree[before].tail.is_none() {
                    tree[before].tail = literal(previous.d, around.c);
                }
                (before, previous) = (parent, around);
            }
            if let Some(&(parent, _)) = outer.last()
                && before != parent
                && tree[before].tail.is_none()
            {
                tree[before].tail = literal(previous.d, region.a);
            }
        }
        if let Some(&(parent, _)) = outer.last() {
            tree[parent].children.push(id);
        }
        let following = regions.get(index + 1).or(next);
        if outer.is_empty() || following.is_some_and(|following| region.d > following.d) {
            outer.push((id, *region));
        }
        last = Some((id, *region));
    }
    let root = outer.first().map_or(Tree::ROOT, |first| first.0);
    while let (Some((id, region)), Some(&(parent, around))) = (last, outer.last()) {
        if tree[id].text.is_none() {
            tree[id].text = literal(region.b, region.c);
        }
        if id != parent && tree[id].tail.is_none() {
            tree[id].tail = literal(region.d, around.c);
        }
        last = outer.pop();
    }
    root
}

/// `literal`: writes letters the way escaped characters are written.
fn escape(text: &str, letters: &[char]) -> String {
    let mut escaped = String::with_capacity(text.len());
    for piece in text.split_inclusive(letters) {
        match piece.strip_suffix(letters) {
            Some(before) => {
                let letter = piece.chars().next_back().map_or(0, u32::from);
                escaped += &format!("{before}{STX}{letter}{ETX}");
            }
            None => escaped += piece,
        }
    }
    escaped
}
