//! Attribute lists, `{: #id .class key="value" }`.

use std::borrow::Cow;

use crate::doc::Doc;
use crate::serialize::is_flag;
use crate::text::{after, line_end, part, rstrip};
use crate::tree::{Id, Text, Tree};

/// The name of an attribute and its value, if it has one.
pub type Attribute<'t> = (&'t str, Option<&'t str>);

/// `get_attrs_and_remainder`. The rest starts with a `}` unless it is empty.
pub fn read_attributes(text: &str) -> (Vec<Attribute<'_>>, &str) {
    let mut found = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(next) = rest.strip_prefix(' ') {
            rest = next;
            continue;
        }
        let end = rest.find([' ', '=', '}']).unwrap_or(rest.len());
        if end == 0 {
            break;
        }
        let name = part(rest, 0..end);
        let value = after(rest, end).strip_prefix('=').and_then(read_value);
        let (attribute, length) = match value {
            Some((value, length)) => ((name, Some(value)), end + 1 + length),
            None => (word(name), end),
        };
        found.push(attribute);
        rest = after(rest, length);
    }
    (found, after(rest, rest.find('}').unwrap_or(rest.len())))
}

/// The value behind a `=` and how long it is with its quotes.
fn read_value(text: &str) -> Option<(&str, usize)> {
    for quote in ['"', '\''] {
        if let Some(inside) = text.strip_prefix(quote)
            && let Some(end) = inside.find([quote, '\n'])
            && after(inside, end).starts_with(quote)
        {
            return Some((part(inside, 0..end), end + 2));
        }
    }
    let end = text.find([' ', '=', '}']).unwrap_or(text.len());
    (end > 0).then(|| (part(text, 0..end), end))
}

fn word(name: &str) -> Attribute<'_> {
    match (name.strip_prefix('.'), name.strip_prefix('#')) {
        (Some(class), _) => (".", Some(class)),
        (_, Some(id)) => ("id", Some(id)),
        _ => (name, None),
    }
}

/// `sanitize_name`.
pub fn sanitize(name: &str) -> Cow<'_, str> {
    if name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b':' | b'-' | b'.'))
    {
        return Cow::Borrowed(name);
    }
    let mut clean = String::with_capacity(name.len());
    let mut was_odd = false;
    for letter in name.chars() {
        let is_odd = !is_name(letter);
        if !is_odd {
            clean.push(letter);
        } else if !was_odd {
            clean.push('_');
        }
        was_odd = is_odd;
    }
    Cow::Owned(clean)
}

fn is_name(letter: char) -> bool {
    matches!(letter,
        'A'..='Z' | '_' | 'a'..='z' | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{2ff}'
        | '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}' | '\u{200c}'..='\u{200d}' | '\u{2070}'..='\u{218f}'
        | '\u{2c00}'..='\u{2fef}' | '\u{3001}'..='\u{d7ff}' | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}'
        | ':' | '-' | '.' | '0'..='9' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
}

/// Where a list of attributes is looked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// In a line of its own at the end.
    LastLine,
    /// At the end of the last line.
    End,
}

/// `AttrListTreeprocessor`.
pub fn attributes(tree: &mut Tree, doc: &Doc) {
    for id in tree.all(Tree::ROOT) {
        if doc.is_block(tree.tag(id)) {
            block(tree, doc, id);
        } else if tree[id].tail().starts_with('{') {
            inline(tree, doc, id);
        }
    }
}

fn block(tree: &mut Tree, doc: &Doc, id: Id) {
    let is_header = matches!(tree.tag(id), "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
    let place = if is_header || matches!(tree.tag(id), "dt" | "td" | "th") {
        Place::End
    } else {
        Place::LastLine
    };
    let holder = tail_holder(tree, id);
    let text = holder.map_or(tree[id].text(), |child| tree[child].tail());
    let Some((start, list)) = find(text, place) else {
        return;
    };
    let (found, rest) = read_attributes(list);
    if !rest.is_empty() {
        return;
    }
    let found: Vec<_> = found
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.map(str::to_owned)))
        .collect();
    let mut text = part(text, 0..start);
    if is_header {
        text = rstrip(text.trim_end_matches('#'));
    }
    let text = Text::plain(text);
    match holder {
        Some(child) => tree[child].tail = text,
        None => tree[id].text = text,
    }
    assign(tree, doc, id, found);
}

/// The child whose tail comes last in an element, unless that is empty.
fn tail_holder(tree: &Tree, id: Id) -> Option<Id> {
    let children = &tree[id].children;
    let list = children
        .iter()
        .position(|&child| matches!(tree.tag(child), "ul" | "ol"));
    let list = list.filter(|_| tree.tag(id) == "li");
    let last = children
        .get(list.unwrap_or(children.len()).checked_sub(1)?)
        .copied();
    last.filter(|&last| !tree[last].tail().is_empty())
}

fn inline(tree: &mut Tree, doc: &Doc, id: Id) {
    let tail = tree[id].tail();
    let line = part(tail, 0..line_end(tail, 0));
    let Some((list, end)) = line
        .rfind('}')
        .and_then(|end| Some((inside(part(line, 0..end))?, end + 1)))
    else {
        return;
    };
    let (found, rest) = read_attributes(list);
    let found: Vec<_> = found
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.map(str::to_owned)))
        .collect();
    let tail = format!("{}{rest}", after(tail, end));
    tree[id].tail = Text::plain(tail);
    assign(tree, doc, id, found);
}

/// What stands behind `{`, an optional colon and spaces. It has to start with something else than a space.
fn inside(text: &str) -> Option<&str> {
    let text = text.strip_prefix('{')?;
    let is_right = |text: &&str| !text.starts_with('}') && !text.is_empty();
    let without_colon = text
        .strip_prefix(':')
        .map(|text| text.trim_start_matches(' '))
        .filter(is_right);
    without_colon.or_else(|| Some(text.trim_start_matches(' ')).filter(is_right))
}

/// Finds a list at the end of a text, and where it starts with the space in front of it.
fn find(text: &str, place: Place) -> Option<(usize, &str)> {
    if !text.contains('}') {
        return None;
    }
    let text = text.strip_suffix('\n').unwrap_or(text);
    let line_start = text.rfind('\n').map_or(0, |found| found + 1);
    let line = after(text, line_start)
        .trim_end_matches(' ')
        .strip_suffix('}')?;
    if place == Place::LastLine {
        let start = line_start.checked_sub(1)?;
        return Some((start, inside(line.trim_start_matches(' '))?));
    }
    line.match_indices(" {").find_map(|(index, _)| {
        let list = inside(after(line, index + 1))?;
        Some((
            line_start + part(line, 0..index).trim_end_matches(' ').len(),
            list,
        ))
    })
}

/// `assign_attrs`.
fn assign(tree: &mut Tree, doc: &Doc, id: Id, found: Vec<(String, Option<String>)>) {
    let node = &mut tree[id];
    let mut class = node.get("class").map(str::to_owned);
    let mut changes = Vec::with_capacity(found.len() + 1);
    let mut has_class = false;
    for (name, value) in found {
        if name == "." {
            let names = class.get_or_insert_default();
            if !names.is_empty() {
                names.push(' ');
            }
            *names += &value.unwrap_or_default();
            changes.push(("class".to_owned(), None));
            has_class = true;
            continue;
        }
        let name = sanitize(&name).into_owned();
        let value = value.or_else(|| {
            Some(name.clone()).filter(|name| is_flag(&name.to_lowercase(), doc.is_xhtml))
        });
        if name == "class" {
            class.clone_from(&value);
            has_class = true;
        }
        changes.push((name, value));
    }
    if has_class {
        changes.push(("class".to_owned(), class));
    }
    node.set_all(changes);
}
