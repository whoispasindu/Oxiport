//! `xmltotxt`: writes a body as plain text or Markdown.

use std::collections::HashMap;
use std::rc::Rc;

use crate::dom::{Id, filled};
use crate::names::{Name, Set};
use crate::run::{CARRIED, CONSUMING, FORMATTABLE, Run};
use crate::syntax::{Marker, block_start, code_block, code_span, escape, wrap};
use crate::text;

const NEWLINES: Set = Set::of(&[
    Name::GRAPHIC,
    Name::HEAD,
    Name::LB,
    Name::LIST,
    Name::P,
    Name::QUOTE,
    Name::ROW,
    Name::TABLE,
]);
const SPECIAL: Set = Set::of(&[
    Name::CODE,
    Name::DEL,
    Name::HEAD,
    Name::HI,
    Name::REF,
    Name::ITEM,
    Name::CELL,
]);
const SPACED: Set = Set::of(&[Name::HEAD, Name::P, Name::QUOTE, Name::TABLE]);
const PARAGRAPH_END: &str = "\n\u{2424}\n";

/// A warning about a link: its text, its attributes and whether it has text.
pub struct Warning {
    /// Whether the target is missing, not the text.
    pub no_target: bool,
    /// The text of the link.
    pub text: String,
    /// The attributes.
    pub attributes: Vec<(String, String)>,
}

/// The pieces written so far.
#[derive(Default)]
struct Out {
    text: String,
    last: Option<char>,
}

impl Out {
    fn push(&mut self, piece: &str) {
        self.text.push_str(piece);
        self.last = piece.chars().next_back();
    }

    fn push_spaced(&mut self, piece: &str) {
        let piece = if self.is_separated() {
            piece.strip_prefix(' ').unwrap_or(piece)
        } else {
            piece
        };
        if !piece.is_empty() {
            self.push(piece);
        }
    }

    fn is_separated(&self) -> bool {
        matches!(self.last, None | Some(' ' | '\n' | '|'))
    }

    fn is_at_line_start(&self) -> bool {
        matches!(self.last, None | Some('\n'))
    }
}

/// Where an element is.
#[derive(Clone, Copy, Default)]
struct Place {
    in_cell: bool,
    in_item: bool,
}

struct Writer<'r, 'a> {
    run: &'r mut Run<'a>,
    formatting: bool,
    positions: HashMap<Id, usize>,
    warnings: Vec<Warning>,
}

fn escape_cell(text: String, in_cell: bool) -> String {
    if in_cell && text.contains(['|', '\n']) {
        text.replace('|', "\\|").replace('\n', " ")
    } else {
        text
    }
}

fn link(brackets: &str, url: Option<&str>, prefix: &str) -> String {
    let Some(url) = url else {
        return [prefix, "[", brackets, "]"].concat();
    };
    if !url.contains([' ', '<', '>', '(', ')']) {
        return [prefix, "[", brackets, "](", url, ")"].concat();
    }
    let url = url
        .replace('\\', "\\\\")
        .replace('<', "\\<")
        .replace('>', "\\>");
    [prefix, "[", brackets, "](<", &url, ">)"].concat()
}

impl Run<'_> {
    /// `xmltotxt`, with the warnings that it logs.
    pub fn write_text(&mut self, body: Id, formatting: bool) -> (String, Vec<Warning>) {
        let copy = self.dom.copy(body);
        self.unescape_tree(copy);
        if formatting {
            self.escape_tree(copy);
            self.collapse_emphasis(copy, 0);
            self.merge_adjacent(copy);
            self.strip_block_spaces(copy);
        }
        let mut writer = Writer {
            run: self,
            formatting,
            positions: HashMap::new(),
            warnings: Vec::new(),
        };
        let mut out = Out::default();
        writer.write(copy, &mut out, Place::default(), false);
        (
            text::sanitize(&out.text, true, false).unwrap_or_default(),
            writer.warnings,
        )
    }

    fn unescape(&self, source: Option<&Rc<str>>) -> Option<Rc<str>> {
        let source = source?;
        let may_hold_entity = source.split('&').skip(1).any(|rest| {
            rest.starts_with(|c: char| c == '#' || c.is_ascii_alphabetic()) && rest.contains(';')
        });
        if !may_hold_entity {
            return None;
        }
        self.call::<String>("unescape_text", (&**source,))
            .map(Rc::from)
    }

    fn unescape_tree(&mut self, top: Id) {
        for id in self.dom.all(top).collect::<Vec<_>>() {
            if let Some(text) = self.unescape(self.dom.node(id).text.as_ref()) {
                self.dom.edit(id).text = Some(text);
            }
            if let Some(tail) = self.unescape(self.dom.node(id).tail.as_ref()) {
                self.dom.edit(id).tail = Some(tail);
            }
            if self.dom.tag(id) != Name::GRAPHIC {
                continue;
            }
            for name in [Name::TITLE, Name::ALT] {
                if let Some(value) = self.unescape(self.dom.get(id, name)) {
                    self.dom.set(id, name, value);
                }
            }
        }
    }

    fn escape_prose(&self, source: Option<&Rc<str>>) -> Option<Rc<str>> {
        let source = source?;
        if source.contains(['\\', '$']) {
            return self
                .call::<String>("escape_and_convert_math", (&**source,))
                .map(Rc::from);
        }
        escape(source).map(Rc::from)
    }

    fn escape_tree(&mut self, top: Id) {
        let mut current = Some(top);
        while let Some(id) = current {
            let is_code = self.dom.tag(id) == Name::CODE
                || self.dom.tag(id) == Name::HI && self.marker(id) == Marker::Code;
            if !is_code && let Some(text) = self.escape_prose(self.dom.node(id).text.as_ref()) {
                self.dom.edit(id).text = Some(text);
            }
            if id != top
                && let Some(tail) = self.escape_prose(self.dom.node(id).tail.as_ref())
            {
                self.dom.edit(id).tail = Some(tail);
            }
            let first = self.dom.first(id).filter(|_| !is_code);
            current = first.or_else(|| self.dom.after_subtree(top, id));
        }
    }

    fn marker(&self, id: Id) -> Marker {
        Marker::of(self.dom.value(id, Name::REND))
    }

    fn collapse_emphasis(&mut self, id: Id, mut active: u8) {
        if self.dom.tag(id) == Name::HI {
            active |= self.marker(id).bit();
            while let Some(child) = self.redundant_child(id, active) {
                let text = self.dom.text(child).unwrap_or("");
                let text = [self.dom.text(id).unwrap_or(""), text].concat();
                self.dom.edit(id).text = Some(text.into());
                for inner in self.dom.child_list(child) {
                    self.dom.append(id, inner);
                }
                self.dom.delete(child, false);
            }
        }
        for child in self.dom.child_list(id) {
            self.collapse_emphasis(child, active);
        }
    }

    fn redundant_child(&self, id: Id, active: u8) -> Option<Id> {
        let is_blank = |text: Option<&str>| text::strip(text.unwrap_or("")).is_empty();
        let child = self
            .dom
            .first(id)
            .filter(|child| self.dom.next(*child).is_none())?;
        let is_redundant = is_blank(self.dom.text(id))
            && self.dom.tag(child) == Name::HI
            && is_blank(self.dom.tail(child))
            && self.marker(child).bit() & active != 0;
        is_redundant.then_some(child)
    }

    fn merge_adjacent(&mut self, id: Id) {
        let children = self.dom.child_list(id);
        for child in &children {
            self.merge_adjacent(*child);
        }
        for pair in children.windows(2).rev() {
            let [current, next] = *pair else { continue };
            let is_plain = |id| self.dom.tag(id) == Name::HI && self.dom.is_leaf(id);
            let rend = self.dom.get(current, Name::REND);
            let is_same =
                rend == self.dom.get(next, Name::REND) && self.marker(current).is_mergeable();
            let tail = self.dom.tail(current).unwrap_or("");
            if !is_plain(current) || !is_plain(next) || !is_same || !text::strip(tail).is_empty() {
                continue;
            }
            let text = [
                self.dom.text(current).unwrap_or(""),
                tail,
                self.dom.text(next).unwrap_or(""),
            ]
            .concat();
            let tail = self.dom.node(next).tail.clone();
            (self.dom.edit(current).text, self.dom.edit(current).tail) = (Some(text.into()), tail);
            self.dom.delete(next, false);
        }
    }
}

impl Writer<'_, '_> {
    fn consumes_children(&self, id: Id) -> bool {
        CONSUMING.has(self.run.dom.tag(id)) && !self.run.dom.is_leaf(id)
    }

    fn heading_prefix(&self, id: Id) -> String {
        let level = self.run.dom.value(id, Name::REND).chars().nth(1);
        let level = level
            .filter(|c| matches!(c, '1'..='6'))
            .and_then(|c| c.to_digit(10))
            .unwrap_or(2);
        "#".repeat(level as usize) + " "
    }

    fn escape_brackets(&self, source: &str) -> String {
        if !source.contains(['[', ']']) {
            return source.to_owned();
        }
        if source.contains('`') {
            return self
                .run
                .call("escape_brackets", (source,))
                .unwrap_or_default();
        }
        let mut out = String::with_capacity(source.len() + 2);
        let mut previous = ' ';
        for c in source.chars() {
            if matches!(c, '[' | ']') && previous != '\\' {
                out.push('\\');
            }
            out.push(c);
            previous = c;
        }
        out
    }

    fn image(&self, id: Id) -> String {
        let value = |name| self.run.dom.value(id, name);
        let both = [value(Name::TITLE), " ", value(Name::ALT)].concat();
        let alt = text::strip(&both);
        let escaped = if self.formatting { escape(alt) } else { None };
        link(
            &self.escape_brackets(escaped.as_deref().unwrap_or(alt)),
            Some(value(Name::SRC)),
            "!",
        )
    }

    fn list_marker(&mut self, item: Id, formatting: bool) -> String {
        let dom = &self.run.dom;
        let outer = dom.ancestors(item).find(|id| dom.tag(*id) == Name::ITEM);
        let mut marker = match outer {
            Some(outer) => {
                let len = self.list_marker(outer, formatting).len();
                " ".repeat(len)
            }
            None => {
                let depth = dom
                    .ancestors(item)
                    .filter(|id| dom.tag(*id) == Name::LIST)
                    .count();
                "  ".repeat(depth.saturating_sub(1))
            }
        };
        let dom = &self.run.dom;
        let parent = dom.parent(item);
        let kind = parent.map_or("", |parent| dom.value(parent, Name::REND));
        if formatting && kind == "ol" {
            let position = self.position(item, parent);
            marker.push_str(&format!("{position}. "));
        } else if kind == "dl" && dom.value(item, Name::REND).starts_with("dd-") {
            marker.push_str("  ");
        } else {
            marker.push_str("- ");
        }
        marker
    }

    fn position(&mut self, item: Id, parent: Option<Id>) -> usize {
        if let (None, Some(parent)) = (self.positions.get(&item), parent) {
            let mut position = 1;
            for child in self.run.dom.child_list(parent) {
                self.positions.insert(child, position);
                position += usize::from(self.run.dom.tag(child) == Name::ITEM);
            }
        }
        self.positions.get(&item).copied().unwrap_or(1)
    }

    fn inline_text(&mut self, id: Id) -> String {
        let mut out = self.run.dom.text(id).unwrap_or("").to_owned();
        for child in self.run.dom.child_list(id) {
            match self.run.dom.tag(child) {
                Name::GRAPHIC => out.push_str(&self.image(child)),
                Name::LB => out.push('\n'),
                tag if FORMATTABLE.has(tag) => out.push_str(&self.element_text(child, false)),
                _ => out.push_str(self.run.dom.text(child).unwrap_or("")),
            }
            out.push_str(self.run.dom.tail(child).unwrap_or(""));
        }
        out
    }

    /// `replace_element_text`.
    fn element_text(&mut self, id: Id, in_cell: bool) -> String {
        let tag = self.run.dom.tag(id);
        let mut out = if self.consumes_children(id) {
            self.inline_text(id)
        } else {
            self.run.dom.text(id).unwrap_or("").to_owned()
        };
        if self.formatting && !out.is_empty() {
            out = self.format(id, out, in_cell);
        }
        if tag == Name::REF {
            out = self.link_text(id, out);
        }
        if tag == Name::CELL {
            out = text::strip(&out).to_owned();
            if !out.is_empty() && !self.run.dom.is_leaf(id) {
                out.push(' ');
            }
        }
        out
    }

    fn format(&mut self, id: Id, mut out: String, in_cell: bool) -> String {
        match self.run.dom.tag(id) {
            Name::P | Name::QUOTE | Name::ITEM if !in_cell => {
                if let Some(place) = block_start(&out) {
                    out.insert(place, '\\');
                }
                out
            }
            Name::ARTICLE | Name::LIST | Name::TABLE => text::strip(&out).to_owned(),
            Name::HEAD if !in_cell => self.heading_prefix(id) + &out,
            Name::DEL => wrap(&out, "~~", "~~"),
            Name::HI => self.run.marker(id).wrap(out),
            Name::CODE => self.code(id, out),
            _ => out,
        }
    }

    fn code(&mut self, id: Id, mut out: String) -> String {
        let breaks: Vec<Id> = self.run.dom.find(id, Name::LB).collect();
        if breaks.is_empty() && !out.contains('\n') {
            return code_span(&out);
        }
        for line_break in breaks {
            out.push('\n');
            out.push_str(self.run.dom.tail(line_break).unwrap_or(""));
            self.run.dom.delete(line_break, false);
        }
        code_block(&out, self.run.dom.value(id, Name::REND))
    }

    fn link_text(&mut self, id: Id, out: String) -> String {
        let stripped = text::strip(&out);
        let target = self
            .run
            .dom
            .get(id, Name::TARGET)
            .filter(|target| !target.is_empty());
        if stripped.is_empty() || target.is_none() {
            let list = self.run.dom.attributes(id).iter();
            let list = list.map(|item| {
                (
                    self.run.dom.names.text(item.name).to_owned(),
                    item.value.to_string(),
                )
            });
            let warning = Warning {
                no_target: !stripped.is_empty(),
                text: out.clone(),
                attributes: list.collect(),
            };
            self.warnings.push(warning);
        }
        if stripped.is_empty() {
            return out;
        }
        let link = link(
            &self.escape_brackets(stripped),
            target.map(|target| &**target),
            "",
        );
        out.replacen(stripped, &link, 1)
    }

    fn closes(&self, id: Id, tag: Name) -> bool {
        let dom = &self.run.dom;
        if dom.tag(id) == tag {
            return dom.is_leaf(id);
        }
        dom.next(id)
            .is_none_or(|next| tag == Name::ITEM && dom.tag(next) == Name::ITEM)
    }

    fn opens_item(&self, id: Id) -> bool {
        let dom = &self.run.dom;
        let mut current = id;
        while dom.tag(current) != Name::ITEM {
            let Some(parent) = dom.parent(current) else {
                return false;
            };
            if dom.previous(current).is_some() || text::is_visible(dom.text(parent)) {
                return false;
            }
            current = parent;
        }
        true
    }

    fn needs_marker(&self, item: Id) -> bool {
        let dom = &self.run.dom;
        if text::is_visible(dom.text(item)) {
            return true;
        }
        for child in dom.children(item) {
            if dom.tag(child) == Name::LIST {
                return false;
            }
            let has_image = || dom.all(child).any(|id| dom.tag(id) == Name::GRAPHIC);
            if dom.has_text(child) || text::is_visible(dom.tail(child)) || has_image() {
                return true;
            }
        }
        false
    }

    /// `process_element`.
    fn write(&mut self, id: Id, out: &mut Out, place: Place, is_quoted: bool) {
        let tag = self.run.dom.tag(id);
        let Place { in_cell, in_item } = place;
        let is_quote = tag == Name::QUOTE && self.run.dom.value(id, Name::REND) != "pre";
        if is_quote && self.formatting && !in_cell && !in_item && !is_quoted {
            return self.write_quote(id, out);
        }
        let place = Place {
            in_cell: in_cell || tag == Name::CELL,
            in_item: in_item || tag == Name::ITEM,
        };
        let Place { in_cell, in_item } = place;
        self.write_start(id, out, place);
        let consumes = self.consumes_children(id);
        let is_inline = consumes || filled(&self.run.dom.node(id).text).is_some();
        if tag == Name::ITEM && !in_cell && self.needs_marker(id) {
            out.push(&self.list_marker(id, self.formatting));
        }
        if is_inline && (tag != Name::ITEM || text::is_visible(self.run.dom.text(id))) {
            let text = self.element_text(id, in_cell);
            out.push(&escape_cell(text, in_cell));
        } else if self.formatting && tag == Name::HEAD && !in_cell && !self.run.dom.is_leaf(id) {
            out.push(&self.heading_prefix(id));
        }
        if tag == Name::LIST && in_item && !out.is_at_line_start() {
            out.push("\n");
        }
        if !consumes {
            for child in self.run.dom.child_list(id) {
                self.write(child, out, place, false);
            }
        }
        if !is_inline && !self.write_empty(id, out, place) {
            return;
        }
        self.write_end(id, out, place);
    }

    fn write_start(&self, id: Id, out: &mut Out, place: Place) {
        let dom = &self.run.dom;
        let tag = dom.tag(id);
        if tag == Name::CELL && dom.previous(id).is_none() {
            out.push("| ");
        }
        let starts_with_break = || {
            filled(&dom.node(id).text).is_none()
                && dom
                    .first(id)
                    .is_some_and(|first| dom.tag(first) == Name::LB)
        };
        if NEWLINES.has(tag) && !place.in_cell && !place.in_item && !out.is_separated() {
            out.push("\n");
        } else if SPACED.has(tag)
            && !out.is_separated()
            && !out.last.is_some_and(text::is_space)
            && !starts_with_break()
        {
            out.push(" ");
        }
    }

    /// Write an element without text of its own, false if its tail is written too.
    fn write_empty(&mut self, id: Id, out: &mut Out, place: Place) -> bool {
        let dom = &self.run.dom;
        let tag = dom.tag(id);
        if tag == Name::GRAPHIC {
            out.push(&escape_cell(self.image(id), place.in_cell));
            if let Some(tail) = filled(&dom.node(id).tail) {
                out.push(&escape_cell(
                    [" ", text::strip(tail)].concat(),
                    place.in_cell,
                ));
            }
        } else if tag == Name::ROW {
            let cells: Vec<Id> = dom
                .children(id)
                .filter(|id| dom.tag(*id) == Name::CELL)
                .collect();
            if cells
                .iter()
                .any(|cell| dom.value(*cell, Name::ROLE) == "head")
            {
                out.push(&["\n|", &"---|".repeat(cells.len()), "\n"].concat());
            }
        } else if NEWLINES.has(tag) {
            if !place.in_cell && !(tag == Name::LB && place.in_item && self.opens_item(id)) {
                out.push("\n");
            }
        } else if tag != Name::CELL && tag != Name::ITEM {
            if place.in_cell || text::is_visible(dom.tail(id)) {
                self.write_tail(id, out, place, self.formatting);
            }
            return false;
        }
        true
    }

    fn write_end(&mut self, id: Id, out: &mut Out, place: Place) {
        let tag = self.run.dom.tag(id);
        let Place { in_cell, in_item } = place;
        let last_in_item = in_item && self.closes(id, Name::ITEM);
        let last_in_cell = in_cell && self.closes(id, Name::CELL);
        if NEWLINES.has(tag) && !in_cell && !in_item {
            out.push(if self.formatting && tag != Name::ROW {
                PARAGRAPH_END
            } else {
                "\n"
            });
        } else if tag == Name::CELL {
            out.push(" | ");
        } else if matches!(tag, Name::HEAD | Name::ITEM) && in_cell && !last_in_cell
            || !SPECIAL.has(tag) && !last_in_item && !last_in_cell
        {
            out.push_spaced(" ");
        }
        if tag != Name::GRAPHIC {
            self.write_tail(id, out, place, self.formatting);
        }
        if last_in_item && !in_cell {
            out.push("\n");
        }
    }

    /// `_append_tail`.
    fn write_tail(&mut self, id: Id, out: &mut Out, place: Place, formatting: bool) {
        let Some(tail) = filled(&self.run.dom.node(id).tail).cloned() else {
            return;
        };
        let (tag, core) = (self.run.dom.tag(id), text::strip(&tail));
        let Place { in_cell, in_item } = place;
        if let Some(parent) = self.run.dom.parent(id)
            && formatting
            && tag == Name::LIST
            && in_item
            && !in_cell
            && !core.is_empty()
        {
            let indent = " ".repeat(self.list_marker(parent, true).len());
            return out.push(&["\u{2424}\n", &indent, core].concat());
        }
        if in_cell || in_item || tag == Name::LIST {
            let is_apart =
                !core.is_empty() && (text::starts_with_space(&tail) || !FORMATTABLE.has(tag));
            let mut core = if is_apart {
                [" ", core].concat()
            } else {
                core.to_owned()
            };
            let next = self.run.dom.next(id).map(|next| self.run.dom.tag(next));
            if text::ends_with_space(&tail) && next.is_some_and(|next| CARRIED.has(next)) {
                core.push(' ');
            }
            return out.push_spaced(&escape_cell(core, in_cell));
        }
        out.push(if NEWLINES.has(tag) {
            text::lstrip(&tail)
        } else {
            &tail
        });
    }

    /// `_process_quote`.
    fn write_quote(&mut self, id: Id, out: &mut Out) {
        if !out.is_at_line_start() {
            out.push("\n");
        }
        let tail = self.run.dom.edit(id).tail.take();
        let mut quoted = Out::default();
        self.write(id, &mut quoted, Place::default(), true);
        self.run.dom.edit(id).tail = tail;
        let mut lines: Vec<String> = Vec::new();
        for line in text::lines(&quoted.text).filter(|line| !line.is_empty()) {
            if !line.trim_matches('\u{2424}').is_empty() {
                lines.push(["> ", line].concat());
            } else if lines.last().is_some_and(|last| last != ">") {
                lines.push(">".to_owned());
            }
        }
        while lines.last().is_some_and(|last| last == ">") {
            lines.pop();
        }
        out.push(&lines.join("\n"));
        out.push(PARAGRAPH_END);
        self.write_tail(id, out, Place::default(), true);
    }
}
