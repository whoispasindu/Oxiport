//! The table of contents and the ids of headers.

use std::collections::{HashMap, HashSet};

use crate::blocks::header_tag;
use crate::doc::Doc;
use crate::inline::html_length;
use crate::post::{self, PostStep};
use crate::serialize::{escape, serialize};
use crate::steps::{prettify, unescape};
use crate::text::{Decline, after, is_filled, part, strip};
use crate::tree::{Id, Text, Tree, value_of};

/// The options of the extension.
#[derive(Clone, Debug, Default)]
pub struct TocSettings {
    pub marker: String,
    pub title: String,
    pub title_class: String,
    pub toc_class: String,
    /// The class of the links that headers become, if they become links.
    pub anchor_class: Option<String>,
    /// The text of permanent links, if there are any.
    pub permalink: Option<String>,
    pub permalink_class: String,
    pub permalink_title: String,
    pub is_permalink_first: bool,
    pub base_level: usize,
    pub top: usize,
    pub bottom: usize,
    pub has_prettify: bool,
}

/// A header in the table.
#[derive(Clone, Debug)]
pub struct Entry {
    pub level: usize,
    pub id: String,
    pub name: String,
    pub html: String,
    pub label: String,
    pub children: Vec<usize>,
}

/// The table of contents.
#[derive(Clone, Debug, Default)]
pub struct Toc {
    pub entries: Vec<Entry>,
    /// The entries that are not under another one.
    pub top: Vec<usize>,
    pub html: String,
}

/// Turns the name of a header into an id.
pub type Slug<'a> = &'a dyn Fn(&str) -> Result<String, Decline>;

/// `TocTreeprocessor`.
pub fn toc(
    tree: &mut Tree,
    doc: &Doc,
    settings: &TocSettings,
    post: &[PostStep],
    slug: Slug<'_>,
) -> Result<Toc, Decline> {
    let all = tree.all(Tree::ROOT);
    let ids = all
        .iter()
        .filter_map(|&id| tree[id].get("id"))
        .map(str::to_owned)
        .collect();
    let mut ids = Ids {
        used: ids,
        counters: HashMap::new(),
    };
    let mut entries = Vec::new();
    for id in all {
        if !matches!(tree.tag(id), "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
            continue;
        }
        let level = tree
            .tag(id)
            .bytes()
            .last()
            .map_or(0, |digit| usize::from(digit - b'0'));
        let level = (level + settings.base_level).min(6);
        tree[id].tag = header_tag(level);
        let html = inner_html(tree, doc, id, post)?;
        let mut name = escaped(&strip_tags(&html));
        if tree[id].get("id").is_none_or(str::is_empty) {
            let new = ids.unique(slug(&name)?)?;
            tree[id].set("id", Some(new));
        }
        let mut label = String::new();
        if let Some(given) = take_attribute(tree, id, "data-toc-label") {
            label = strip(&post::run(post, doc, unescape(&given)?)?).to_owned();
            name = escaped(&strip_tags(&label));
        }
        let own = tree[id].get("id").unwrap_or_default().to_owned();
        if (settings.top..=settings.bottom).contains(&level) {
            entries.push(Entry {
                level,
                id: unescape(&own)?,
                name,
                html,
                label,
                children: Vec::new(),
            });
        }
        add_links(tree, settings, id, &own);
    }
    let top = nest(&mut entries);
    let mut toc = Toc {
        entries,
        top,
        html: String::new(),
    };
    let table = build(tree, doc, settings, &toc);
    if !settings.marker.is_empty() {
        replace_marker(tree, Tree::ROOT, &settings.marker, table);
    }
    toc.html = post::run(post, doc, serialize(tree, table, doc.is_xhtml))?;
    Ok(toc)
}

/// Removes an attribute and gives its value, if it had one.
fn take_attribute(tree: &mut Tree, id: Id, name: &str) -> Option<String> {
    let attributes = &mut tree[id].attributes;
    let index = attributes.iter().position(|(key, _)| key == name)?;
    attributes.remove(index).1
}

/// The ids of a document.
struct Ids {
    used: HashSet<String>,
    counters: HashMap<String, u64>,
}

impl Ids {
    /// `unique`.
    fn unique(&mut self, id: String) -> Result<String, Decline> {
        if !id.is_empty() && self.used.insert(id.clone()) {
            return Ok(id);
        }
        if id.contains('\n') {
            return Err(Decline);
        }
        let is_number =
            |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        let (base, mut count) = match id.rsplit_once('_').filter(|(_, number)| is_number(number)) {
            Some((base, number)) => (base, number.parse::<u64>().map_err(|_| Decline)?),
            None => (id.as_str(), 0),
        };
        let known = self.counters.get(base).copied().unwrap_or(0);
        let is_next = count <= known || id == format!("{base}_{}", known + 1);
        if is_next {
            count = count.max(known);
        }
        let mut new;
        loop {
            count = count.checked_add(1).ok_or(Decline)?;
            new = format!("{base}_{count}");
            if self.used.insert(new.clone()) {
                break;
            }
        }
        if is_next {
            self.counters.insert(base.to_owned(), count);
        }
        Ok(new)
    }
}

/// `render_inner_html`, without references to footnotes.
fn inner_html(tree: &mut Tree, doc: &Doc, id: Id, post: &[PostStep]) -> Result<String, Decline> {
    let id = if tree.all(id).iter().any(|&each| tree.tag(each) == "sup") {
        without_notes(tree, id)?
    } else {
        id
    };
    let html = serialize(tree, id, doc.is_xhtml);
    let start = html.find('>').ok_or(Decline)? + 1;
    let end = html.rfind('<').ok_or(Decline)?;
    let html = unescape(part(&html, start..end))?;
    let html = post::run(post, doc, strip(&html).to_owned())?;
    Ok(strip(&html).to_owned())
}

/// `remove_fnrefs`: a copy without the links to footnotes.
fn without_notes(tree: &mut Tree, id: Id) -> Result<Id, Decline> {
    let copy = tree.copy(id);
    for parent in tree.all(copy) {
        let has_empty_id = |id: &Id| {
            let is_empty = |(name, value): &(_, Option<String>)| *name == "id" && value.is_none();
            tree.tag(*id) == "sup" && tree[*id].attributes.iter().any(is_empty)
        };
        if tree[parent].children.iter().any(has_empty_id) {
            return Err(Decline);
        }
        let is_note = |tree: &Tree, id: Id| {
            tree.tag(id) == "sup"
                && tree[id]
                    .get("id")
                    .is_some_and(|value| value.starts_with("fnref"))
        };
        let mut carried = String::new();
        let mut kept = Vec::new();
        for child in std::mem::take(&mut tree[parent].children).into_iter().rev() {
            if is_note(tree, child) {
                carried.insert_str(0, tree[child].tail());
                continue;
            }
            if !carried.is_empty() {
                let tail = format!("{}{carried}", tree[child].tail());
                tree[child].tail = Text::plain(tail);
                carried.clear();
            }
            kept.push(child);
        }
        kept.reverse();
        tree[parent].children = kept;
        if !carried.is_empty() {
            let text = format!("{}{carried}", tree[parent].text());
            tree[parent].text = Text::plain(text);
        }
    }
    Ok(copy)
}

/// `escape_cdata`.
fn escaped(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    escape(text, &mut output);
    output
}

/// `strip_tags`.
fn strip_tags(html: &str) -> String {
    let mut text = html.to_owned();
    while let Some(start) = text.find("<!--")
        && let Some(length) = after(&text, start).find("-->")
    {
        text.replace_range(start..start + length + "-->".len(), "");
    }
    let mut kept = String::with_capacity(text.len());
    let mut start = 0;
    while let Some(found) = after(&text, start).find('<') {
        let at = start + found;
        kept += part(&text, start..at);
        let length = html_length(after(&text, at));
        if length.is_none() {
            kept.push('<');
        }
        start = at + length.unwrap_or(1);
    }
    kept += after(&text, start);
    let words: Vec<_> = kept
        .split(crate::chars::is_space)
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" ")
}

fn add_links(tree: &mut Tree, settings: &TocSettings, id: Id, own: &str) {
    if let Some(class) = &settings.anchor_class {
        let anchor = tree.make("a");
        tree[anchor].text = tree[id].text.replace(Text::empty());
        tree[anchor].children = std::mem::replace(&mut tree[id].children, vec![anchor]);
        tree[anchor].set("href", Some(format!("#{own}")));
        tree[anchor].set("class", Some(class.clone()));
    }
    let Some(text) = &settings.permalink else {
        return;
    };
    let link = tree.make("a");
    tree[link].text = Text::plain(text.as_str());
    tree[link].set("href", Some(format!("#{own}")));
    tree[link].set("class", Some(settings.permalink_class.clone()));
    if !settings.permalink_title.is_empty() {
        tree[link].set("title", Some(settings.permalink_title.clone()));
    }
    if settings.is_permalink_first {
        tree[link].tail = tree[id].text.replace(Text::empty());
        tree[id].children.insert(0, link);
    } else {
        tree[id].children.push(link);
    }
}

/// `nest_toc_tokens`: puts every entry under the one it belongs to. Gives those at the top.
fn nest(entries: &mut [Entry]) -> Vec<usize> {
    let mut top = Vec::new();
    let mut levels: Vec<usize> = Vec::new();
    let mut parents: Vec<usize> = Vec::new();
    for index in 0..entries.len() {
        let level = entries[index].level;
        if index == 0 {
            levels.push(level);
            top.push(index);
            continue;
        }
        if levels.last().is_some_and(|&last| level < last) {
            levels.pop();
            while parents
                .last()
                .is_some_and(|&parent| level <= entries[parent].level)
            {
                parents.pop();
                levels.pop();
            }
            levels.push(level);
        }
        if levels.last() == Some(&level) {
            match parents.last() {
                Some(&parent) => entries[parent].children.push(index),
                None => top.push(index),
            }
        } else {
            entries[index - 1].children.push(index);
            parents.push(index - 1);
            levels.push(level);
        }
    }
    top
}

/// `build_toc_div`.
fn build(tree: &mut Tree, doc: &Doc, settings: &TocSettings, toc: &Toc) -> Id {
    let table = tree.make("div");
    tree[table].set("class", Some(settings.toc_class.clone()));
    if !settings.title.is_empty() {
        let title = tree.add(table, "span");
        if !settings.title_class.is_empty() {
            tree[title].set("class", Some(settings.title_class.clone()));
        }
        tree[title].text = Text::plain(settings.title.as_str());
    }
    add_list(tree, toc, &toc.top, table);
    if settings.has_prettify {
        prettify(tree, doc, table);
    }
    table
}

fn add_list(tree: &mut Tree, toc: &Toc, entries: &[usize], parent: Id) {
    let list = tree.add(parent, "ul");
    for entry in entries.iter().filter_map(|&index| toc.entries.get(index)) {
        let item = tree.add(list, "li");
        let link = tree.add(item, "a");
        tree[link].text = Text::plain(entry.name.as_str());
        tree[link].set("href", Some(format!("#{}", entry.id)));
        if !entry.children.is_empty() {
            add_list(tree, toc, &entry.children, item);
        }
    }
}

fn replace_marker(tree: &mut Tree, parent: Id, marker: &str, table: Id) {
    for index in 0..tree[parent].children.len() {
        let child = tree[parent].children[index];
        if matches!(
            tree.tag(child),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre" | "code"
        ) {
            continue;
        }
        let text = value_of(&tree[child].text);
        if tree[child].children.is_empty() && is_filled(text) && strip(text) == marker {
            tree[parent].children[index] = table;
        } else {
            replace_marker(tree, child, marker, table);
        }
    }
}
