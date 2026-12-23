//! The main extractor: `extract_content` and `extract_comments`.

use std::collections::HashSet;
use std::rc::Rc;

use crate::blocks::CATALOG;
use crate::dom::{Id, filled};
use crate::names::{Name, Set};
use crate::run::{FORMATTABLE, Focus, Run};
use crate::select;
use crate::text;

const MIN_DUPLICATE_LENGTH: usize = 50;
const DEDUPE_SCAN_CAP: usize = 200_000;
const REBUILT: Set = Set::of(&[Name::CODE, Name::QUOTE, Name::LIST, Name::TABLE]);
const SPACED: Set = Set::of(&[Name::CODE, Name::PRE]);
const LINE_BREAK: Set = Set::of(&[Name::LB]);

/// A body and its text.
pub type Body = (Id, String);

impl Run<'_> {
    /// `" ".join(body.itertext()).strip()`.
    pub fn body_text(&self, body: Id) -> String {
        text::strip(&self.dom.spaced_content(body)).to_owned()
    }

    /// `_elem_text`.
    pub fn element_text(&self, id: Id) -> String {
        text::trim(&self.dom.content(id))
    }

    fn has_enough_paragraphs(&self, page: Id, minimum: i64) -> bool {
        const P: Set = Set::of(&[Name::P]);
        let (mut len, mut enough) = (0, false);
        for id in self.dom.all(page) {
            if self.dom.tag(id) == Name::P && !self.dom.is_inside(id, P) {
                self.dom.each_text(id, |text| {
                    len += text::len(text) as i64;
                    enough = enough || len >= minimum;
                });
                if enough {
                    return true;
                }
            }
        }
        false
    }

    /// The elements that the main extractor looks at.
    fn frame_elements(&self, frame: Id, tags: Set) -> Vec<Id> {
        let list: Vec<Id> = self.dom.below(frame).collect();
        let only = |set: Set| list.iter().all(|id| set.has(self.dom.tag(*id)));
        let is_open_div = self.dom.tag(frame) == Name::DIV && tags.has(Name::DIV);
        if only(LINE_BREAK) || is_open_div && only(FORMATTABLE.with(LINE_BREAK)) {
            vec![frame]
        } else {
            list
        }
    }

    fn extract_frame(&mut self, frame: Id, body: Id, tags: Set) -> Option<Id> {
        let list = self.frame_elements(frame, tags);
        let mut lead = None;
        if list != [frame] && text::is_visible(self.dom.text(frame)) {
            let paragraph = self.dom.create(Name::P);
            self.dom.edit(paragraph).text = self.dom.node(frame).text.clone();
            lead = self.process_node(paragraph);
        }
        for id in list {
            if self.dom.root(id) == body {
                continue;
            }
            let (tag, tail) = (self.dom.tag(id), self.dom.node(id).tail.clone());
            let block = self.handle_element(id, tags);
            if let Some(block) = block {
                self.dom.append(body, block);
                if self.dom.root(id) != body {
                    self.dom.edit(id).tag = Name::DONE;
                }
            }
            let is_dropped = block.is_none_or(|block| self.dom.tail(block).is_none());
            if REBUILT.has(tag) && is_dropped && text::is_visible(tail.as_deref()) {
                let paragraph = self.dom.create(Name::P);
                self.dom.edit(paragraph).text = tail;
                if self.process_node(paragraph).is_some() {
                    self.dom.append(body, paragraph);
                }
            }
        }
        lead
    }

    fn extract_body(&mut self, tree: Id) -> (Id, Set) {
        let mut tags = CATALOG;
        if self.options.tables {
            tags = tags.with(Set::of(&[Name::TABLE, Name::TD, Name::TH, Name::TR]));
        }
        if self.options.images {
            tags = tags.with(Set::of(&[Name::GRAPHIC]));
        }
        if self.options.links {
            tags = tags.with(Set::of(&[Name::REF]));
        }
        let body = self.dom.create(Name::BODY);
        for expression in 0..select::BODIES {
            let Some(frame) = select::body(&self.dom, tree, expression) else {
                continue;
            };
            self.prune_sections(frame, tags, false);
            if self.dom.is_leaf(frame) {
                continue;
            }
            let minimum = self
                .options
                .min_extracted
                .saturating_mul(if self.is_precise() { 1 } else { 3 });
            if !self.has_enough_paragraphs(tree, minimum) {
                tags = tags.with(Set::of(&[Name::DIV]));
            }
            let start = self.dom.count(body);
            let lead = self.extract_frame(frame, body, tags);
            while let Some(last) = self
                .dom
                .last(body)
                .filter(|last| matches!(self.dom.tag(*last), Name::HEAD | Name::REF))
            {
                self.dom.delete(last, false);
            }
            if self
                .dom
                .children(body)
                .filter(|id| self.dom.tag(*id) != Name::GRAPHIC)
                .count()
                > 1
            {
                if let Some(lead) = lead {
                    let next = self.dom.children(body).nth(start);
                    self.dom.insert(body, lead, next);
                }
                break;
            }
        }
        (body, tags)
    }

    fn follows_colon(&self, list: Id) -> bool {
        let Some(previous) = self.dom.previous(list) else {
            return false;
        };
        let content = || self.dom.content(previous);
        self.dom.tag(previous) == Name::P
            && content()
                .trim_end_matches([' ', '\t', '\r', '\n'])
                .ends_with(':')
    }

    fn is_recoverable(&self, id: Id) -> bool {
        match self.dom.tag(id) {
            Name::CODE | Name::P | Name::QUOTE | Name::TABLE => true,
            Name::DIV => self.is_recall() || self.dom.value(id, Name::CLASS).contains("w3-code"),
            Name::LB => self.is_recall(),
            Name::LIST => {
                self.is_recall() || self.options.focus == Focus::Balanced && self.follows_colon(id)
            }
            _ => false,
        }
    }

    fn image_sources(&self, top: Id) -> HashSet<Option<&Rc<str>>> {
        let images = self
            .dom
            .all(top)
            .filter(|id| self.dom.tag(*id) == Name::GRAPHIC);
        images.map(|id| self.dom.get(id, Name::SRC)).collect()
    }

    /// `recover_wild_text`.
    fn recover_text(&mut self, tree: Id, body: Id, mut tags: Set, consumed: &HashSet<Id>) {
        if self.is_recall() {
            tags = tags.with(Set::of(&[Name::DIV, Name::LB]));
        }
        self.prune_sections(tree, tags, self.options.fast);
        let candidates: Vec<Id> = self
            .dom
            .below(tree)
            .filter(|id| self.is_recoverable(*id))
            .collect();
        let mut known: HashSet<String> = self
            .dom
            .children(body)
            .map(|id| self.element_text(id))
            .collect();
        let texts: Vec<String> = self
            .dom
            .children(body)
            .map(|id| self.element_text(id))
            .collect();
        let mut existing = texts
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let mut existing_len = text::len(&existing);
        let mut handled: HashSet<Id> = HashSet::new();
        for id in candidates {
            if consumed.contains(&id)
                || self.dom.ancestors(id).any(|above| handled.contains(&above))
            {
                continue;
            }
            let Some(block) = self.handle_element(id, tags) else {
                continue;
            };
            if block == id {
                handled.insert(id);
            }
            let text = self.element_text(block);
            if text.is_empty() {
                let images = self.image_sources(block);
                if !images.is_empty() && images.is_subset(&self.image_sources(body)) {
                    continue;
                }
            }
            let is_small = existing_len <= DEDUPE_SCAN_CAP;
            let tail = self
                .dom
                .tail(block)
                .filter(|tail| text::is_visible(Some(tail)));
            let fragment = tail
                .map(|tail| text::trim(&[&text, tail].concat()))
                .unwrap_or_default();
            if !text.is_empty() {
                let is_long = text::len(&text) > MIN_DUPLICATE_LENGTH;
                let is_repeated = || {
                    is_long && existing.contains(&text)
                        || !fragment.is_empty() && existing.contains(&fragment)
                };
                if known.contains(&text) || is_small && is_repeated() {
                    continue;
                }
            }
            if self.options.focus == Focus::Balanced && self.dom.tag(block) == Name::LIST {
                self.dom.set(block, Name::DEFERRED, "1".into());
            }
            self.dom.append(body, block);
            if is_small {
                let added = if fragment.is_empty() {
                    &text
                } else {
                    &fragment
                };
                existing.push('\n');
                existing.push_str(added);
                existing_len += 1 + text::len(added);
            }
            known.insert(text);
        }
    }

    /// The lists that were recovered after a colon.
    pub fn deferred_lists(&self, body: Id) -> Vec<Id> {
        let is_deferred = |id: &Id| {
            self.dom.tag(*id) == Name::LIST && self.dom.get(*id, Name::DEFERRED).is_some()
        };
        self.dom.children(body).filter(is_deferred).collect()
    }

    /// Treat recovered lists like all others.
    pub fn accept_deferred(&mut self, lists: &[Id]) {
        for list in lists {
            self.dom
                .keep_attributes(*list, |attribute| attribute.name != Name::DEFERRED);
        }
    }

    fn recover(&mut self, order: &[Id], backup: Id, body: Id, tags: Set) -> String {
        let is_done = |(_, id): &(usize, &Id)| self.dom.tag(**id) == Name::DONE;
        let consumed = order
            .iter()
            .enumerate()
            .filter(is_done)
            .map(|(place, _)| backup + place as Id)
            .collect();
        self.recover_text(backup, body, tags, &consumed);
        let text = self.body_text(body);
        let deferred = self.deferred_lists(body);
        if deferred.is_empty() {
            return text;
        }
        let rest = self.dom.copy(body);
        for list in self.deferred_lists(rest) {
            self.dom.delete(list, false);
        }
        let rest = self.body_text(rest);
        if self.is_enough(text::len(&rest), 1) {
            return rest;
        }
        self.accept_deferred(&deferred);
        text
    }

    /// `extract_content`.
    pub fn extract_content(&mut self, tree: Id) -> Body {
        let backup = self.dom.copy(tree);
        let order: Vec<Id> = self.dom.all(tree).collect();
        let (body, tags) = self.extract_body(tree);
        let mut text = self.body_text(body);
        if self.dom.is_leaf(body) || !self.is_enough(text::len(&text), 1) {
            text = self.recover(&order, backup, body, tags);
        }
        let mut previous = None;
        for id in self.dom.child_list(body) {
            let current = Some(self.element_text(id));
            let is_long = current
                .as_ref()
                .is_some_and(|text| text::len(text) > MIN_DUPLICATE_LENGTH);
            if is_long && current == previous {
                self.dom.delete(id, false);
            } else {
                previous = current;
            }
        }
        self.dom.strip_elements(body, |tag| tag == Name::DONE, true);
        self.dom.strip_tags(body, |tag| tag == Name::DIV);
        for id in self
            .dom
            .below(body)
            .filter(|id| self.dom.tag(*id) == Name::LB)
            .collect::<Vec<_>>()
        {
            if filled(&self.dom.node(id).tail).is_some_and(|tail| !text::is_visible(Some(tail)))
                && !self.dom.is_inside(id, SPACED)
            {
                self.dom.edit(id).tail = None;
            }
        }
        (body, text)
    }

    /// `extract_comments`.
    pub fn extract_comments(&mut self, tree: Id) -> Body {
        let body = self.dom.create(Name::BODY);
        for expression in 0..select::COMMENT_SECTIONS {
            let Some(section) = select::comment_section(&self.dom, tree, expression) else {
                continue;
            };
            self.collect_comments(section, body);
            if !self.dom.is_leaf(body) {
                self.dom.delete(section, false);
                break;
            }
        }
        self.tidy_comments(body);
        self.strip_block_spaces(body);
        let text = self.body_text(body);
        (body, text)
    }

    fn collect_comments(&mut self, section: Id, body: Id) {
        self.delete_all(select::answer_forms(&self.dom, section));
        let quotes = self
            .dom
            .below(section)
            .filter(|id| matches!(self.dom.tag(*id), Name::CITE | Name::QUOTE));
        self.delete_all(quotes.collect());
        self.delete_all(select::comment_noise(&self.dom, section));
        self.dom
            .strip_tags(section, |tag| matches!(tag, Name::REF | Name::SPAN));
        for id in select::comment_texts(&self.dom, section) {
            self.dom.edit(id).tag = Name::P;
        }
        for id in self.dom.below(section).collect::<Vec<_>>() {
            if !CATALOG.has(self.dom.tag(id)) || self.dom.ancestors(id).any(|above| above == body) {
                continue;
            }
            let comment = if self.dom.tag(id) == Name::P && !self.dom.is_leaf(id) {
                let paragraph = self.handle_paragraph(id, CATALOG);
                if let Some(paragraph) = paragraph {
                    self.dom.edit(paragraph).tail = self.dom.node(id).tail.clone();
                }
                paragraph
            } else {
                self.handle_textnode(id, true, false)
            };
            if let Some(comment) = comment {
                self.dom.clear_attributes(comment);
                self.dom.append(body, comment);
            }
        }
    }

    /// `sanitize_tree` for the comments.
    fn tidy_comments(&mut self, body: Id) {
        const PROTECTED: Set = Set::of(&[
            Name::CELL,
            Name::HEAD,
            Name::HI,
            Name::ITEM,
            Name::P,
            Name::QUOTE,
            Name::REF,
            Name::TD,
            Name::CODE,
            Name::PRE,
        ]);
        for id in self.dom.all(body).collect::<Vec<_>>() {
            let tags = [Some(self.dom.tag(id)), self.dom.parent_tag(id)];
            let any = |set: Set| tags.iter().flatten().any(|tag| set.has(*tag));
            let (preserve, trailing) = (any(SPACED), any(PROTECTED));
            let names: Vec<Name> = self
                .dom
                .attributes(id)
                .iter()
                .map(|attribute| attribute.name)
                .collect();
            if names
                .iter()
                .any(|name| self.dom.names.text(*name).contains(':'))
            {
                self.fail();
            }
            let sanitize = |text: &Option<Rc<str>>| match filled(text) {
                Some(text) => text::sanitize(text, preserve, trailing).map(Rc::from),
                None => text.clone(),
            };
            let node = self.dom.node(id);
            let (text, tail) = (sanitize(&node.text), sanitize(&node.tail));
            (self.dom.edit(id).text, self.dom.edit(id).tail) = (text, tail);
        }
    }

    /// `_strip_block_whitespace`.
    pub fn strip_block_spaces(&mut self, body: Id) {
        const BLOCKS: Set = Set::of(&[Name::P, Name::QUOTE, Name::HEAD]);
        for id in self
            .dom
            .all(body)
            .filter(|id| BLOCKS.has(self.dom.tag(*id)))
            .collect::<Vec<_>>()
        {
            let last = self.dom.last(id);
            let node = self.dom.edit(id);
            if let Some(text) = filled(&node.text) {
                let short = if last.is_some() {
                    text::lstrip(text)
                } else {
                    text::strip(text)
                };
                node.text = Some(short.into());
            }
            let Some(last) = last else { continue };
            let node = self.dom.edit(last);
            if let Some(tail) = filled(&node.tail) {
                node.tail = Some(text::rstrip(tail).into());
            }
        }
    }
}
