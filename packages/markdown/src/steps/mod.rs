//! The steps on the finished tree, `Treeprocessor`.

mod abbreviations;
mod attributes;
mod notes;
mod toc;

pub use abbreviations::abbreviations;
pub use attributes::{attributes, read_attributes, sanitize};
pub use notes::{add_notes, duplicates, reorder};
pub use toc::{Toc, TocSettings, toc};

use crate::doc::Doc;
use crate::text::{Decline, ETX, STX, after, is_filled, part, rstrip};
use crate::tree::{Id, Kind, Node, Text, Tree};

/// `PrettifyTreeprocessor`.
pub fn prettify(tree: &mut Tree, doc: &Doc, root: Id) {
    prettify_element(tree, doc, root);
    for id in tree.all(root) {
        if tree.tag(id) == "br" {
            let tail = if is_filled(tree[id].tail()) {
                format!("\n{}", tree[id].tail())
            } else {
                "\n".to_owned()
            };
            tree[id].tail = Text::plain(tail);
        }
    }
    for id in tree.all(root) {
        let code = tree[id]
            .children
            .first()
            .copied()
            .filter(|_| tree.tag(id) == "pre");
        if let Some(code) =
            code.filter(|&code| tree.tag(code) == "code" && tree[code].children.is_empty())
            && let Some(text) = &tree[code].text
        {
            tree[code].text = Text::atomic(format!("{}\n", rstrip(&text.value)));
        }
    }
}

fn prettify_element(tree: &mut Tree, doc: &Doc, id: Id) {
    if doc.is_block(tree.tag(id)) && !matches!(tree.tag(id), "code" | "pre") {
        let first = tree[id].children.first().copied();
        if !is_filled(tree[id].text()) && first.is_some_and(|first| doc.is_block(tree.tag(first))) {
            tree[id].text = Text::plain("\n");
        }
        for child in tree[id].children.clone() {
            if doc.is_block(tree.tag(child)) {
                prettify_element(tree, doc, child);
            }
        }
    }
    if !is_filled(tree[id].tail()) {
        tree[id].tail = Text::plain("\n");
    }
}

/// `HiliteTreeprocessor`: hands every block of code to the highlighter.
pub fn highlight(
    tree: &mut Tree,
    doc: &mut Doc,
    highlighter: &dyn Fn(&str) -> Result<String, Decline>,
) -> Result<(), Decline> {
    for id in tree.all(Tree::ROOT) {
        let [code] = tree[id].children[..] else {
            continue;
        };
        if tree.tag(id) != "pre" || tree.tag(code) != "code" {
            continue;
        }
        if let Some(text) = &tree[code].text {
            let html = highlighter(&text.value)?;
            tree[id] = Node {
                tag: "p".into(),
                text: Text::plain(doc.stash.store(html)),
                ..Node::default()
            };
        }
    }
    Ok(())
}

/// `UnescapeTreeprocessor`.
pub fn unescape_tree(tree: &mut Tree) -> Result<(), Decline> {
    for id in tree.all(Tree::ROOT) {
        let is_code = tree.tag(id) == "code";
        let node = &mut tree[id];
        let texts = [node.text.as_mut().filter(|_| !is_code), node.tail.as_mut()];
        for text in texts
            .into_iter()
            .flatten()
            .filter(|text| !text.value.is_empty())
        {
            text.kind = Kind::Plain;
            restore(&mut text.value)?;
        }
        for value in node
            .attributes
            .iter_mut()
            .filter_map(|(_, value)| value.as_mut())
        {
            restore(value)?;
        }
    }
    Ok(())
}

fn restore(value: &mut String) -> Result<(), Decline> {
    if value.contains(STX) {
        *value = unescape(value)?;
    }
    Ok(())
}

/// Turns the numbers that stand for escaped characters back into them.
pub fn unescape(text: &str) -> Result<String, Decline> {
    if !text.contains(STX) {
        return Ok(text.to_owned());
    }
    let mut output = String::with_capacity(text.len());
    let mut start = 0;
    while let Some(found) = after(text, start).find(STX) {
        let at = start + found;
        output += part(text, start..at);
        let rest = after(text, at + 1);
        let end = rest
            .find(|letter: char| !letter.is_ascii_digit())
            .unwrap_or(rest.len());
        if end > 0 && after(rest, end).starts_with(ETX) {
            let number = part(rest, 0..end).parse().map_err(|_| Decline)?;
            output.push(char::from_u32(number).ok_or(Decline)?);
            start = at + end + 2;
        } else {
            output.push(STX);
            start = at + 1;
        }
    }
    output += after(text, start);
    Ok(output)
}
