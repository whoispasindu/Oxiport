//! The list of footnotes at the end of a document.

use crate::blocks::{Parser, Rule};
use crate::doc::Doc;
use crate::footnotes::{BACKLINK, SPACE, fill};
use crate::text::Decline;
use crate::tree::{Id, Text, Tree};

const LINK_CLASS: &str = "footnote-backref";

/// `FootnoteTreeprocessor`: adds the list of all footnotes. Gives the start of the last ordered list.
pub fn add_notes(
    tree: &mut Tree,
    doc: &mut Doc,
    rules: &[Rule],
    start: String,
) -> Result<String, Decline> {
    if doc.notes.texts.len() == 0 {
        return Ok(start);
    }
    let mut start = start;
    let list_box = tree.make("div");
    tree[list_box].set("class", Some("footnote".to_owned()));
    tree.add(list_box, "hr");
    let list = tree.add(list_box, "ol");
    let ids: Vec<String> = doc
        .notes
        .texts
        .iter()
        .map(|(id, _)| id.to_owned())
        .collect();
    for (index, id) in ids.iter().enumerate() {
        let item = tree.add(list, "li");
        tree[item].set("id", Some(doc.notes.id(id)));
        let surrogate = tree.make("div");
        let text = doc.notes.texts.get(id).cloned().ok_or(Decline)?;
        let mut parser = Parser::new(tree, doc, rules, start);
        parser.parse(surrogate, &text)?;
        start = parser.start;
        if doc.notes.texts.len() != ids.len() {
            return Err(Decline);
        }
        tree[item].children = std::mem::take(&mut tree[surrogate].children);
        let link = backlink(tree, doc, id, index + 1);
        add_link(tree, item, link)?;
    }
    place(tree, doc, list_box);
    Ok(start)
}

fn backlink(tree: &mut Tree, doc: &Doc, id: &str, number: usize) -> Id {
    let link = tree.make("a");
    tree[link].set("href", Some(format!("#{}", doc.notes.reference_id(id))));
    tree[link].set("class", Some(LINK_CLASS.to_owned()));
    tree[link].set(
        "title",
        Some(fill(&doc.notes.settings.backlink_title, number)),
    );
    tree[link].text = Text::plain(BACKLINK);
    link
}

fn add_link(tree: &mut Tree, item: Id, link: Id) -> Result<(), Decline> {
    let Some(last) = tree.last(item) else {
        return Ok(());
    };
    let paragraph = if tree.tag(last) == "p" {
        let text = tree[last].text.as_ref().ok_or(Decline)?;
        tree[last].text = Text::plain(format!("{}{SPACE}", text.value));
        last
    } else {
        tree.add(item, "p")
    };
    tree[paragraph].children.push(link);
    Ok(())
}

/// Puts the list where the marker is, or at the end.
fn place(tree: &mut Tree, doc: &Doc, list_box: Id) {
    let Some((parent, index, is_text)) = find_marker(tree, Tree::ROOT, &doc.notes.settings.marker)
    else {
        tree[Tree::ROOT].children.push(list_box);
        return;
    };
    if is_text {
        tree[parent].children[index] = list_box;
    } else {
        let child = tree[parent].children[index];
        tree[parent].children.insert(index + 1, list_box);
        tree[child].tail = None;
    }
}

/// `findFootnotesPlaceholder`.
fn find_marker(tree: &Tree, parent: Id, marker: &str) -> Option<(Id, usize, bool)> {
    let is_marked = |text: &str| !text.is_empty() && text.contains(marker);
    tree[parent]
        .children
        .iter()
        .enumerate()
        .find_map(|(index, &child)| {
            if is_marked(tree[child].text()) {
                Some((parent, index, true))
            } else if is_marked(tree[child].tail()) {
                Some((parent, index, false))
            } else {
                find_marker(tree, child, marker)
            }
        })
}

fn is_note_box(tree: &Tree, id: Id) -> bool {
    tree.tag(id) == "div" && tree[id].get("class") == Some("footnote")
}

/// The first link back to the text in an element.
fn find_link(tree: &Tree, id: Id) -> Option<Id> {
    tree.all(id)
        .into_iter()
        .find(|&each| tree.tag(each) == "a" && tree[each].get("class") == Some(LINK_CLASS))
}

/// `FootnoteReorderingProcessor`: sorts the footnotes by their first use.
pub fn reorder(tree: &mut Tree, doc: &Doc) -> Result<(), Decline> {
    let notes = &doc.notes;
    if notes.texts.len() == 0
        || notes
            .order
            .iter()
            .map(|(id, ())| id)
            .eq(notes.texts.iter().map(|(id, _)| id))
    {
        return Ok(());
    }
    let Some(parent) = tree
        .all(Tree::ROOT)
        .into_iter()
        .find(|&id| is_note_box(tree, id))
    else {
        return Ok(());
    };
    let position = tree[parent]
        .children
        .iter()
        .position(|&id| tree.tag(id) == "ol")
        .ok_or(Decline)?;
    let old = tree[parent].children.remove(position);
    let mut items: Vec<Id> = tree[old]
        .children
        .iter()
        .copied()
        .filter(|&id| tree.tag(id) == "li")
        .collect();
    let separator = notes.settings.separator.as_str();
    items.sort_by_cached_key(|&item| {
        let id = tree[item].get("id").unwrap_or_default();
        let name = id.split_once(separator).map_or(id, |found| found.1);
        notes.order.position(name).unwrap_or(notes.texts.len())
    });
    let list = tree.add(parent, "ol");
    for (index, &item) in items.iter().enumerate() {
        let link = find_link(tree, item).ok_or(Decline)?;
        tree[link].set(
            "title",
            Some(fill(&notes.settings.backlink_title, index + 1)),
        );
    }
    tree[list].children = items;
    Ok(())
}

/// `FootnotePostTreeprocessor`: adds a link back for every other place that uses a footnote.
pub fn duplicates(tree: &mut Tree, doc: &Doc) -> Result<(), Decline> {
    for note_box in tree.all(Tree::ROOT) {
        if !is_note_box(tree, note_box) {
            continue;
        }
        let list = tree
            .all(note_box)
            .into_iter()
            .find(|&id| tree.tag(id) == "ol");
        for item in list
            .map(|list| tree[list].children.clone())
            .unwrap_or_default()
        {
            let (name, rest) = doc.notes.split(tree[item].get("id").unwrap_or_default())?;
            let reference = format!("{name}ref{}{rest}", doc.notes.settings.separator);
            let count = doc.notes.found.get(&reference).copied().unwrap_or(0);
            if count > 1 {
                add_duplicates(tree, doc, item, count)?;
            }
        }
    }
    Ok(())
}

fn add_duplicates(tree: &mut Tree, doc: &Doc, item: Id, count: usize) -> Result<(), Decline> {
    let Some(link) = find_link(tree, item) else {
        return Ok(());
    };
    let target = tree[link].get("href").ok_or(Decline)?.to_owned();
    let (name, rest) = doc.notes.split(&target)?;
    let last = tree.last(item).ok_or(Decline)?;
    if !tree[link].children.is_empty() {
        return Err(Decline);
    }
    for index in 2..=count {
        let copy = tree.make("a");
        tree[copy] = tree[link].clone();
        tree[copy].set(
            "href",
            Some(format!(
                "{name}{index}{}{rest}",
                doc.notes.settings.separator
            )),
        );
        tree[last].children.push(copy);
    }
    Ok(())
}
