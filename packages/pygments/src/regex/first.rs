//! Which bytes a match can start with.

use super::bytes::FirstBytes;
use super::node::{Node, Repeat};

/// The first bytes of a part that is followed by something else.
pub fn first_bytes(node: &Node, after: FirstBytes) -> FirstBytes {
    match node {
        Node::Char(ch) => {
            let mut first = FirstBytes::default();
            first.add(*ch.encode_utf8(&mut [0; 4]).as_bytes().first().unwrap_or(&0));
            first
        }
        Node::Set(set) => set.first_bytes(),
        Node::Join(nodes) => nodes
            .iter()
            .rev()
            .fold(after, |after, node| first_bytes(node, after)),
        Node::Either(nodes) => nodes
            .iter()
            .map(|node| first_bytes(node, after))
            .fold(FirstBytes::default(), FirstBytes::or),
        Node::Repeat(repeat) => repeat_bytes(repeat, after),
        Node::Group(_, node) => first_bytes(node, after),
        Node::Look(look) if look.back == 0 && !look.negate => {
            first_bytes(&look.node, FirstBytes::ANY).and(after)
        }
        Node::Same { .. } => FirstBytes::ANY,
        Node::Look(_) | Node::At(_) => after,
    }
}

fn repeat_bytes(repeat: &Repeat, after: FirstBytes) -> FirstBytes {
    if repeat.max == Some(0) {
        return after;
    }
    if repeat.min == 0 {
        return first_bytes(&repeat.node, after).or(after);
    }
    let can_skip = repeat.node.can_be_empty();
    first_bytes(&repeat.node, if can_skip { FirstBytes::ANY } else { after })
}
