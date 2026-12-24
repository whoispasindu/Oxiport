//! Turns the tree into HTML.

use crate::text::{after, part};
use crate::tree::{Id, Tree};

/// Elements without an end tag.
const EMPTY: [&str; 17] = [
    "area", "base", "basefont", "br", "col", "embed", "frame", "hr", "img", "input", "isindex",
    "link", "meta", "param", "source", "track", "wbr",
];

const HTML_FLAGS: [&str; 25] = [
    "allowfullscreen",
    "async",
    "autofocus",
    "autoplay",
    "checked",
    "controls",
    "default",
    "defer",
    "disabled",
    "formnovalidate",
    "hidden",
    "inert",
    "ismap",
    "itemscope",
    "loop",
    "multiple",
    "muted",
    "nomodule",
    "novalidate",
    "open",
    "playsinline",
    "readonly",
    "required",
    "reversed",
    "selected",
];

const XHTML_FLAGS: [&str; 12] = [
    "checked", "compact", "declare", "defer", "disabled", "ismap", "multiple", "noresize",
    "noshade", "nowrap", "readonly", "selected",
];

/// Whether an attribute needs no value in the output format.
pub fn is_flag(name: &str, is_xhtml: bool) -> bool {
    if is_xhtml {
        XHTML_FLAGS.contains(&name)
    } else {
        HTML_FLAGS.contains(&name)
    }
}

/// An element with everything in it and its tail as HTML.
pub fn serialize(tree: &Tree, id: Id, is_xhtml: bool) -> String {
    let mut output = String::new();
    write(tree, id, is_xhtml, &mut output);
    output
}

fn write(tree: &Tree, id: Id, is_xhtml: bool, output: &mut String) {
    let node = &tree[id];
    output.push('<');
    *output += &node.tag;
    write_attributes(tree, id, is_xhtml, output);
    let is_empty = EMPTY.contains(&&*node.tag);
    if is_empty && is_xhtml {
        *output += " />";
    } else {
        output.push('>');
        escape(node.text(), output);
        for &child in &node.children {
            write(tree, child, is_xhtml, output);
        }
        if !is_empty {
            *output += "</";
            *output += &node.tag;
            output.push('>');
        }
    }
    escape(node.tail(), output);
}

fn write_attributes(tree: &Tree, id: Id, is_xhtml: bool, output: &mut String) {
    let mut attributes: Vec<_> = tree[id].attributes.iter().collect();
    attributes.sort_by(|one, two| one.0.cmp(&two.0));
    for (name, value) in attributes {
        output.push(' ');
        *output += name;
        let Some(value) = value.as_ref().map(|value| escape_attribute(value)) else {
            continue;
        };
        if is_xhtml || *name != value || !is_flag(name, false) {
            *output += "=\"";
            *output += &value;
            output.push('"');
        }
    }
}

/// `_escape_cdata`.
pub fn escape(text: &str, output: &mut String) {
    let mut start = 0;
    for (index, letter) in text.match_indices(['&', '<', '>']) {
        let entity = match letter {
            "<" => "&lt;",
            ">" => "&gt;",
            _ if is_entity(after(text, index + 1)) => continue,
            _ => "&amp;",
        };
        *output += part(text, start..index);
        *output += entity;
        start = index + 1;
    }
    *output += after(text, start);
}

/// `_escape_attrib_html`.
pub fn escape_attribute(text: &str) -> String {
    let mut output = String::with_capacity(text.len() + 8);
    escape(text, &mut output);
    if output.contains('"') {
        output.replace('"', "&quot;")
    } else {
        output
    }
}

/// Whether an entity starts behind the `&`. Python ignores case in a way that lets four more letters pass.
fn is_entity(text: &str) -> bool {
    let is_letter = |letter: char| {
        letter.is_ascii_alphanumeric()
            || matches!(letter, '\u{130}' | '\u{131}' | '\u{17f}' | '\u{212a}')
    };
    let rest = match text.strip_prefix('#') {
        None => text.trim_start_matches(is_letter),
        Some(number) => match number.strip_prefix(['x', 'X']) {
            Some(digits) => digits.trim_start_matches(|letter: char| letter.is_ascii_hexdigit()),
            None => number.trim_start_matches(|letter: char| letter.is_ascii_digit()),
        },
    };
    let taken = part(text, 0..text.len() - rest.len());
    rest.starts_with(';') && !matches!(taken, "" | "#" | "#x" | "#X")
}
