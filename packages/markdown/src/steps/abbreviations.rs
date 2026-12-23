//! Abbreviations.

use std::collections::HashMap;

use crate::chars::is_word;
use crate::doc::Doc;
use crate::text::{Decline, after, char_at, char_before, part};
use crate::tree::{Id, Kind, Text, Tree};

/// The abbreviations by their first letter, longest first.
struct Known<'d> {
    names: HashMap<char, Vec<(&'d str, &'d str)>>,
}

impl<'d> Known<'d> {
    fn new(doc: &'d Doc) -> Self {
        let mut all: Vec<_> = doc
            .abbreviations
            .iter()
            .map(|(name, title)| (name, title.as_str()))
            .collect();
        all.sort_by_key(|(name, _)| std::cmp::Reverse(name.chars().count()));
        let mut names: HashMap<_, Vec<_>> = HashMap::new();
        for (name, title) in all {
            names
                .entry(name.chars().next().unwrap_or_default())
                .or_default()
                .push((name, title));
        }
        Self { names }
    }

    /// All places with an abbreviation: where it starts, and its name and title.
    fn find(&self, text: &str) -> Vec<(usize, &'d str, &'d str)> {
        let mut found = Vec::new();
        let mut next = 0;
        for (index, letter) in text.char_indices() {
            if index < next {
                continue;
            }
            let Some(names) = self.names.get(&letter).filter(|_| is_boundary(text, index)) else {
                continue;
            };
            let rest = after(text, index);
            let is_here = |(name, _): &&(&str, &str)| {
                rest.starts_with(name) && is_boundary(text, index + name.len())
            };
            if let Some(&(name, title)) = names.iter().find(is_here) {
                next = index + name.len();
                found.push((index, name, title));
            }
        }
        found
    }
}

/// `\b`.
fn is_boundary(text: &str, index: usize) -> bool {
    char_before(text, index).is_some_and(is_word) != char_at(text, index).is_some_and(is_word)
}

/// `AbbrTreeprocessor`.
pub fn abbreviations(tree: &mut Tree, doc: &Doc) -> Result<(), Decline> {
    if doc.abbreviations.iter().any(|(name, _)| name.is_empty()) {
        return Err(Decline);
    }
    if doc.abbreviations.len() > 0 {
        mark(tree, &Known::new(doc), Tree::ROOT);
    }
    Ok(())
}

fn mark(tree: &mut Tree, known: &Known<'_>, id: Id) {
    for index in (0..tree[id].children.len()).rev() {
        let child = tree[id].children[index];
        mark(tree, known, child);
        if let Some((tail, added)) = split(tree, known, tree[child].tail.clone()) {
            tree[child].tail = tail;
            tree[id].children.splice(index + 1..index + 1, added);
        }
    }
    if let Some((text, added)) = split(tree, known, tree[id].text.clone()) {
        tree[id].text = text;
        tree[id].children.splice(0..0, added);
    }
}

/// Gives what stays of a text and the elements that go behind it.
fn split(
    tree: &mut Tree,
    known: &Known<'_>,
    text: Option<Text>,
) -> Option<(Option<Text>, Vec<Id>)> {
    let text = text.filter(|text| text.kind != Kind::Atomic)?.value;
    let mut found = known.find(&text);
    found.retain(|(_, _, title)| !title.is_empty());
    let first = found.first()?.0;
    let ends = found.iter().skip(1).map(|next| next.0).chain([text.len()]);
    let mut added = Vec::new();
    for (&(start, name, title), end) in found.iter().zip(ends) {
        let id = tree.make("abbr");
        tree[id].set("title", Some(title.to_owned()));
        tree[id].text = Text::atomic(name);
        tree[id].tail = Text::plain(part(&text, start + name.len()..end));
        added.push(id);
    }
    Some((Text::plain(part(&text, 0..first)), added))
}
