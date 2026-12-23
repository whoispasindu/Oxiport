//! Reads the text that lxml writes for a tree, and writes a tree as text for lxml.

use std::collections::HashMap;
use std::rc::Rc;

use crate::dom::{Attribute, Dom, Id};
use crate::flags::{Flags, flags};
use crate::names::Name;

const MAX_DEPTH: usize = 200;

struct Reader<'a> {
    rest: &'a str,
    flags: HashMap<&'a str, (Rc<str>, Flags)>,
}

impl<'a> Reader<'a> {
    fn take(&mut self, end: usize) -> Option<&'a str> {
        let (taken, rest) = self.rest.split_at_checked(end)?;
        self.rest = rest;
        Some(taken)
    }

    fn take_until(&mut self, end: char) -> Option<&'a str> {
        let taken = self.take(self.rest.find(end)?)?;
        self.take(end.len_utf8())?;
        Some(taken)
    }

    fn name(&mut self, dom: &mut Dom) -> Option<Name> {
        let text = self.take(self.rest.find([' ', '>', '/'])?)?;
        settable(text).map(|text| dom.names.get(text))
    }

    fn attributes(&mut self, dom: &mut Dom) -> Option<Vec<Attribute>> {
        let mut list = Vec::new();
        while let Some(rest) = self.rest.strip_prefix(' ') {
            self.rest = rest;
            let first = rest.chars().next()?.len_utf8();
            let text = self.take(first + rest.get(first..)?.find("=\"")?)?;
            let name = dom.names.get(settable(text)?);
            self.take(2)?;
            let raw = self.take_until('"')?;
            let (value, flags) = if matches!(name, Name::CLASS | Name::ID) {
                self.marked(raw)?
            } else {
                (decode(raw)?.into(), Flags::NONE)
            };
            list.push(Attribute { name, value, flags });
        }
        Some(list)
    }

    fn marked(&mut self, raw: &'a str) -> Option<(Rc<str>, Flags)> {
        if let Some(found) = self.flags.get(raw) {
            return Some(found.clone());
        }
        let value: Rc<str> = decode(raw)?.into();
        let found = (value.clone(), flags(&value));
        self.flags.insert(raw, found.clone());
        Some(found)
    }
}

/// A name that lxml accepts when the original sets it: braces hold a namespace there.
fn settable(name: &str) -> Option<&str> {
    (!name.contains(['{', '}'])).then_some(name)
}

/// Whether lxml refuses a character when the original sets a text that holds it.
fn is_refused(c: char) -> bool {
    c < ' ' && !matches!(c, '\t' | '\n' | '\r') || matches!(c, '\u{FFFE}' | '\u{FFFF}')
}

fn decode(text: &str) -> Option<std::borrow::Cow<'_, str>> {
    let Some(first) = text.find('&') else {
        return Some(text.into());
    };
    let (mut out, mut rest) = (text.get(..first)?.to_owned(), text.get(first..)?);
    while let Some(entity) = rest.strip_prefix('&') {
        let (name, after) = entity.split_once(';')?;
        out.push(match name {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            name => {
                char::from_u32(name.strip_prefix('#')?.parse().ok()?).filter(|c| !is_refused(*c))?
            }
        });
        let end = after.find('&').unwrap_or(after.len());
        out.push_str(after.get(..end)?);
        rest = after.get(end..)?;
    }
    Some(out.into())
}

/// Build a tree, or nothing if the text holds something unusual.
pub fn read(dom: &mut Dom, source: &str) -> Option<Id> {
    if source.contains(is_refused) {
        return None;
    }
    let mut reader = Reader {
        rest: source,
        flags: HashMap::new(),
    };
    let mut open: Vec<Id> = Vec::new();
    let mut root = None;
    loop {
        let raw = reader.take(reader.rest.find('<').unwrap_or(reader.rest.len()))?;
        if !raw.is_empty() {
            let parent = *open.last()?;
            let text = Some(Rc::from(decode(raw)?));
            match dom.last(parent) {
                Some(last) => dom.edit(last).tail = text,
                None => dom.edit(parent).text = text,
            }
        }
        if reader.rest.is_empty() {
            return root.filter(|_| open.is_empty());
        }
        reader.take(1)?;
        if reader.rest.starts_with('/') {
            reader.take_until('>')?;
            open.pop()?;
            continue;
        }
        if reader.rest.starts_with(['!', '?']) || open.len() > MAX_DEPTH {
            return None;
        }
        let id = match open.last() {
            Some(parent) => dom.create_in(*parent, Name::DONE),
            None if root.is_none() => dom.create(Name::DONE),
            None => return None,
        };
        root = root.or(Some(id));
        let tag = reader.name(dom)?;
        let attributes = reader.attributes(dom)?;
        dom.edit(id).tag = tag;
        dom.set_attributes(id, attributes);
        if reader.rest.starts_with("/>") {
            reader.take(2)?;
        } else {
            reader.rest = reader.rest.strip_prefix('>')?;
            open.push(id);
        }
    }
}

/// Write a text or the value of an attribute.
pub fn encode(out: &mut String, text: &str, in_attribute: bool) {
    let special =
        |c| matches!(c, '<' | '>' | '&' | '\r') || in_attribute && matches!(c, '"' | '\n' | '\t');
    if !text.contains(special) {
        return out.push_str(text);
    }
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '\r' => out.push_str("&#13;"),
            '"' if in_attribute => out.push_str("&quot;"),
            '\n' if in_attribute => out.push_str("&#10;"),
            '\t' if in_attribute => out.push_str("&#9;"),
            c => out.push(c),
        }
    }
}

/// `tostring(element, encoding=str)` without the tail.
pub fn write(dom: &Dom, top: Id) -> String {
    let mut out = String::with_capacity(4096);
    let mut current = top;
    loop {
        let tag = dom.names.text(dom.tag(current));
        out.push('<');
        out.push_str(tag);
        for attribute in dom.attributes(current) {
            out.push(' ');
            out.push_str(dom.names.text(attribute.name));
            out.push_str("=\"");
            encode(&mut out, &attribute.value, true);
            out.push('"');
        }
        let text = dom.text(current);
        if dom.is_leaf(current) && text.is_none() {
            out.push_str("/>");
        } else {
            out.push('>');
            encode(&mut out, text.unwrap_or(""), false);
            if let Some(first) = dom.first(current) {
                current = first;
                continue;
            }
            close(&mut out, tag);
        }
        loop {
            if current == top {
                return out;
            }
            encode(&mut out, dom.tail(current).unwrap_or(""), false);
            if let Some(next) = dom.next(current) {
                current = next;
                break;
            }
            let Some(parent) = dom.parent(current) else {
                return out;
            };
            current = parent;
            close(&mut out, dom.names.text(dom.tag(current)));
        }
    }
}

fn close(out: &mut String, tag: &str) {
    out.push_str("</");
    out.push_str(tag);
    out.push('>');
}
