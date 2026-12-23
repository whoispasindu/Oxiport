//! Turns the elements of a page into the blocks of the output: paragraphs, lists, quotes, code and titles.

use std::rc::Rc;

use crate::dom::{Id, filled, join};
use crate::names::{Name, Set};
use crate::run::{CARRIED, CONSUMING, Run};
use crate::text;

/// `TAG_CATALOG`.
pub const CATALOG: Set = Set::of(&[
    Name::CODE,
    Name::DEL,
    Name::HEAD,
    Name::HI,
    Name::LB,
    Name::LIST,
    Name::P,
    Name::QUOTE,
]);
const QUOTE_TAGS: Set = CATALOG.with(Set::of(&[Name::REF, Name::GRAPHIC]));
const PROTECTED: Set = Set::of(&[
    Name::CELL,
    Name::HEAD,
    Name::HI,
    Name::ITEM,
    Name::P,
    Name::QUOTE,
    Name::REF,
    Name::TD,
]);
const KEPT: Set = Set::of(&[
    Name::REND,
    Name::ROLE,
    Name::TARGET,
    Name::SRC,
    Name::ALT,
    Name::TITLE,
]);

/// The texts that are not empty, joined by a space.
pub fn join_filled(first: &Option<Rc<str>>, second: &Option<Rc<str>>) -> Rc<str> {
    match (filled(first), filled(second)) {
        (Some(first), Some(second)) => [first, " ", second].concat().into(),
        (Some(text), None) | (None, Some(text)) => text.clone(),
        (None, None) => "".into(),
    }
}

impl Run<'_> {
    fn mark_done(&mut self, top: Id, with_top: bool) {
        for id in self
            .dom
            .all(top)
            .skip(usize::from(!with_top))
            .collect::<Vec<_>>()
        {
            self.dom.edit(id).tag = Name::DONE;
        }
    }

    fn handle_title(&mut self, id: Id) -> Option<Id> {
        let title = if self.dom.is_leaf(id) {
            self.process_node(id)?
        } else {
            let title = self.dom.copy(id);
            self.dom
                .strip_elements(title, |tag| tag == Name::DONE, true);
            self.mark_done(id, false);
            for image in self
                .dom
                .all(title)
                .filter(|id| self.dom.tag(*id) == Name::GRAPHIC)
                .collect::<Vec<_>>()
            {
                self.refine_image(image);
            }
            title
        };
        self.dom.has_text(title).then_some(title)
    }

    fn handle_formatting(&mut self, id: Id) -> Option<Id> {
        let formatting = self.process_node(id)?;
        if self
            .dom
            .parent_tag(id)
            .is_some_and(|tag| PROTECTED.has(tag))
        {
            return Some(formatting);
        }
        let wrapper = self.dom.create(Name::P);
        self.dom.append(wrapper, formatting);
        Some(wrapper)
    }

    fn process_nested(&mut self, source: Id, target: Id) {
        self.dom.edit(target).text = self.dom.node(source).text.clone();
        let mut walk = self.dom.walk_below(source, |_| true);
        while let Some(id) = walk.step(&self.dom) {
            match self.dom.tag(id) {
                Name::LIST => {
                    let list = self.handle_list(id);
                    self.append_block(target, list, id);
                }
                Name::P if !self.dom.is_leaf(id) => {
                    let paragraph = self.handle_paragraph(id, QUOTE_TAGS);
                    self.append_block(target, paragraph, id);
                }
                Name::GRAPHIC => {
                    let image = self.handle_image(id);
                    self.append_block(target, image, id);
                }
                tag if CARRIED.has(tag) => self.define_element(id, target, true),
                _ => {
                    if let Some(last) = self.dom.last(id)
                        && text::is_visible(self.dom.tail(id))
                    {
                        let tail = self.dom.edit(id).tail.take();
                        let slot = &mut self.dom.edit(last).tail;
                        *slot = join(slot.as_deref(), tail.as_deref());
                    }
                    if let Some(node) = self.handle_textnode(id, false, false) {
                        self.define_element(node, target, false);
                    }
                }
            }
            self.dom.edit(id).tag = Name::DONE;
        }
    }

    /// `_append_block`.
    pub fn append_block(&mut self, parent: Id, block: Option<Id>, source: Id) {
        let source_tail = self.dom.node(source).tail.clone();
        if let Some(block) = block {
            self.dom.edit(block).tail = source_tail;
            return self.dom.append(parent, block);
        }
        let Some(tail) = source_tail.filter(|tail| text::is_visible(Some(tail))) else {
            return;
        };
        let is_image = self.dom.tag(source) == Name::GRAPHIC;
        let last = self.dom.last(parent);
        let slot = match last {
            Some(last) => &mut self.dom.edit(last).tail,
            None => &mut self.dom.edit(parent).text,
        };
        let before = slot.as_deref().unwrap_or("");
        let is_first = before.is_empty() && last.is_none();
        let touches = !text::ends_with_space(before) && !text::starts_with_space(&tail);
        let space = if !is_image && !is_first && touches {
            " "
        } else {
            ""
        };
        *slot = Some([before, space, &tail].concat().into());
    }

    fn copy_rendition(&mut self, source: Id, target: Id) {
        if let Some(rend) = self
            .dom
            .get(source, Name::REND)
            .filter(|rend| !rend.is_empty())
            .cloned()
        {
            self.dom.set(target, Name::REND, rend);
        }
    }

    fn copy_attributes(&mut self, source: Id, target: Id) {
        let kept = self
            .dom
            .attributes(source)
            .iter()
            .filter(|attribute| KEPT.has(attribute.name))
            .cloned()
            .collect();
        self.dom.set_attributes(target, kept);
    }

    /// `define_newelem`.
    pub fn define_element(&mut self, source: Id, parent: Id, keep_children: bool) {
        let node = self.dom.node(source);
        let (tag, text, tail) = (node.tag, node.text.clone(), node.tail.clone());
        let child = self.dom.create_in(parent, tag);
        (self.dom.edit(child).text, self.dom.edit(child).tail) = (text, tail);
        self.copy_attributes(source, child);
        if !keep_children {
            return;
        }
        for inner in self.dom.child_list(source) {
            if CARRIED.has(self.dom.tag(inner)) || self.dom.tag(inner) == Name::LB {
                self.define_element(inner, child, true);
                self.mark_done(inner, true);
            }
        }
    }

    /// `handle_lists`.
    pub fn handle_list(&mut self, id: Id) -> Option<Id> {
        let list = self.dom.create(self.dom.tag(id));
        if text::is_visible(self.dom.text(id)) {
            let item = self.dom.create_in(list, Name::ITEM);
            self.dom.edit(item).text = self.dom.node(id).text.clone();
        }
        let mut walk = self.dom.walk_below(id, |tag| tag == Name::ITEM);
        while let Some(source) = walk.step(&self.dom) {
            if self.dom.tag(source) == Name::DONE {
                continue;
            }
            let item = self.dom.create(Name::ITEM);
            if self.dom.is_leaf(source) {
                if let Some(node) = self.process_node(source) {
                    let node = self.dom.node(node);
                    self.dom.edit(item).text = Some(join_filled(&node.text, &node.tail));
                }
            } else {
                self.process_nested(source, item);
                if let (Some(last), true) =
                    (self.dom.last(item), text::is_visible(self.dom.tail(source)))
                {
                    let tail = self.dom.node(source).tail.clone();
                    let slot = &mut self.dom.edit(last).tail;
                    *slot = if text::is_visible(slot.as_deref()) {
                        Some(join_filled(slot, &tail))
                    } else {
                        tail
                    };
                }
            }
            if self.dom.has_text(item) || self.dom.find(item, Name::GRAPHIC).next().is_some() {
                self.copy_rendition(source, item);
                self.dom.append(list, item);
            }
            self.dom.edit(source).tag = Name::DONE;
        }
        self.dom.edit(id).tag = Name::DONE;
        if !self.dom.has_text(list) {
            return None;
        }
        self.copy_rendition(id, list);
        Some(list)
    }

    fn is_code_block(&self, id: Id) -> bool {
        let dom = &self.dom;
        if !dom.value(id, Name::LANG).is_empty() || dom.tag(id) == Name::CODE {
            return true;
        }
        let class = dom
            .parent(id)
            .map_or("", |parent| dom.value(parent, Name::CLASS));
        if class.contains("highlight") || class.contains("codehilite") {
            return true;
        }
        let is_blank = |text: Option<&str>| text::strip(text.unwrap_or("")).is_empty();
        dom.first(id).is_some_and(|child| {
            dom.tag(child) == Name::CODE
                && dom.next(child).is_none()
                && is_blank(dom.text(id))
                && is_blank(dom.tail(child))
        })
    }

    fn code_language(&self, id: Id) -> Option<Rc<str>> {
        let places = || std::iter::once(id).chain(self.dom.find(id, Name::CODE).next());
        let classes = places().flat_map(|id| text::words(self.dom.value(id, Name::CLASS)));
        let hints = classes.filter_map(|name| name.strip_prefix("language-"));
        let mut hints = hints.chain(places().map(|id| self.dom.value(id, Name::LANG)));
        let is_language = |hint: &&str| {
            !hint.is_empty()
                && hint
                    .chars()
                    .all(|c| text::is_word(c) || matches!(c, '+' | '#' | '.' | '-'))
        };
        hints.find(is_language).map(Rc::from)
    }

    fn handle_code(&mut self, id: Id) -> Id {
        let language = self.code_language(id);
        let block = self.dom.copy(id);
        self.mark_done(id, true);
        self.dom.edit(block).tag = Name::CODE;
        for code in self
            .dom
            .all(block)
            .filter(|id| self.dom.tag(*id) == Name::CODE)
            .collect::<Vec<_>>()
        {
            self.dom.clear_attributes(code);
            if let Some(language) = &language {
                self.dom.set(code, Name::REND, language.clone());
            }
        }
        block
    }

    fn handle_quote(&mut self, id: Id) -> Option<Id> {
        if self.is_code_block(id) {
            return Some(self.handle_code(id));
        }
        let quote = self.dom.create(self.dom.tag(id));
        self.copy_rendition(id, quote);
        self.process_nested(id, quote);
        if !self.dom.has_text(quote) {
            return None;
        }
        self.dom.strip_tags(quote, |tag| tag == Name::QUOTE);
        Some(quote)
    }

    fn handle_other(&mut self, id: Id, tags: Set) -> Option<Id> {
        let is_div = self.dom.tag(id) == Name::DIV;
        if is_div && self.dom.value(id, Name::CLASS).contains("w3-code") {
            return Some(self.handle_code(id));
        }
        if !is_div
            || !tags.has(Name::DIV)
            || !self.dom.is_leaf(id) && !text::is_visible(self.dom.text(id))
        {
            return None;
        }
        let node = self.handle_textnode(id, false, true)?;
        if !text::is_visible(self.dom.text(node)) {
            return None;
        }
        self.dom.clear_attributes(node);
        self.dom.edit(node).tag = Name::P;
        Some(node)
    }

    /// `handle_paragraphs`.
    pub fn handle_paragraph(&mut self, id: Id, tags: Set) -> Option<Id> {
        if self.dom.is_leaf(id) {
            return self.process_node(id);
        }
        let paragraph = self.dom.create(self.dom.tag(id));
        self.dom
            .strip_tags(id, |tag| !tags.has(tag) && tag != Name::DONE);
        let mut walk = self.dom.walk(id, |_| true);
        while let Some(child) = walk.step(&self.dom) {
            if let Some(node) = self.handle_textnode(child, false, true) {
                self.add_to_paragraph(paragraph, child, node);
            }
            self.dom.edit(child).tag = Name::DONE;
        }
        if let Some(last) = self.dom.last(paragraph) {
            if self.dom.tag(last) == Name::LB && self.dom.tail(last).is_none() {
                self.dom.delete(last, true);
            }
            return Some(paragraph);
        }
        text::is_visible(self.dom.text(paragraph)).then_some(paragraph)
    }

    fn add_to_paragraph(&mut self, paragraph: Id, child: Id, node: Id) {
        let tag = self.dom.tag(node);
        if tag == Name::P {
            let text = join_filled(&self.dom.node(paragraph).text, &self.dom.node(node).text);
            self.dom.edit(paragraph).text = Some(text);
            return;
        }
        let mut new = self.dom.create(self.dom.tag(child));
        if CONSUMING.has(tag) {
            let wraps = !self.dom.is_leaf(node)
                && (tag == Name::REF
                    || self
                        .dom
                        .children(node)
                        .any(|id| CARRIED.has(self.dom.tag(id))));
            if wraps {
                return self.define_element(node, paragraph, true);
            }
            self.flatten(node);
            self.copy_attributes(child, new);
        }
        let source = self.dom.node(node);
        let (text, tail) = (source.text.clone(), source.tail.clone());
        (self.dom.edit(new).text, self.dom.edit(new).tail) = (text, tail);
        if tag == Name::GRAPHIC {
            new = self.handle_image(node).unwrap_or(new);
        }
        self.dom.append(paragraph, new);
    }

    fn flatten(&mut self, id: Id) {
        let children = self.dom.child_list(id);
        for child in &children {
            let node = self.dom.edit(*child);
            if let (Name::LB, Some(tail)) = (node.tag, filled(&node.tail)) {
                node.tail = Some([" ", text::lstrip(tail)].concat().into());
            } else if text::is_visible(node.text.as_deref()) {
                node.text = join(Some(" "), node.text.as_deref());
            }
        }
        let tags: Vec<Name> = children.iter().map(|id| self.dom.tag(*id)).collect();
        self.dom.strip_tags(id, |tag| tags.contains(&tag));
    }

    /// `handle_textelem`.
    pub fn handle_element(&mut self, id: Id, tags: Set) -> Option<Id> {
        match self.dom.tag(id) {
            Name::LIST => self.handle_list(id),
            Name::CODE | Name::QUOTE => self.handle_quote(id),
            Name::HEAD => self.handle_title(id),
            Name::P => self.handle_paragraph(id, tags),
            Name::LB => {
                if !text::is_visible(self.dom.tail(id)) {
                    return None;
                }
                let node = self.process_node(id)?;
                let paragraph = self.dom.create(Name::P);
                self.dom.edit(paragraph).text = self.dom.node(node).tail.clone();
                Some(paragraph)
            }
            tag if CONSUMING.has(tag) => self.handle_formatting(id),
            Name::TABLE if tags.has(Name::TABLE) => self.handle_table(id, tags),
            Name::GRAPHIC if tags.has(Name::GRAPHIC) => self.handle_image(id),
            _ => self.handle_other(id, tags),
        }
    }
}
