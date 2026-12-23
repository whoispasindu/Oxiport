//! `convert_tags`: from HTML tags to the tags of the output.

use std::rc::Rc;

use crate::dom::{Id, filled};
use crate::images;
use crate::names::{Name, Set};
use crate::run::{HEADINGS, Run};
use crate::text;

const RENDERED: Set = Set::of(&[
    Name::EM,
    Name::I,
    Name::B,
    Name::STRONG,
    Name::U,
    Name::KBD,
    Name::SAMP,
    Name::TT,
    Name::VAR,
    Name::SUB,
    Name::SUP,
]);
const LISTS: Set = Set::of(&[Name::DL, Name::OL, Name::UL]);
const BREAKS: Set = Set::of(&[Name::BR, Name::HR]);
const QUOTES: Set = Set::of(&[Name::BLOCKQUOTE, Name::PRE]);
const DELETIONS: Set = Set::of(&[Name::DEL, Name::S, Name::STRIKE]);
const CONVERTED: Set = HEADINGS
    .with(LISTS)
    .with(BREAKS)
    .with(QUOTES)
    .with(DELETIONS)
    .with(Set::of(&[Name::DETAILS]));
const CODE_SIGNS: [&str; 4] = ["{", "(\"", "('", "\n    "];

fn rendition(tag: Name) -> &'static str {
    match tag {
        Name::EM | Name::I => "#i",
        Name::B | Name::STRONG => "#b",
        Name::U => "#u",
        Name::SUB => "#sub",
        Name::SUP => "#sup",
        _ => "#t",
    }
}

impl Run<'_> {
    /// `convert_tags`.
    pub fn convert_tags(&mut self, tree: Id) {
        self.remove_permalinks(tree);
        if self.options.links {
            self.convert_links(tree);
        } else {
            self.mark_links(tree);
        }
        let mut walk = self.dom.walk(tree, |tag| tag == Name::STRONG);
        while let Some(id) = walk.step(&self.dom) {
            if self
                .dom
                .value(id, Name::CLASS)
                .contains("schema-faq-question")
            {
                self.rename(id, Name::HEAD, "h3");
            }
        }
        let mut walk = self
            .dom
            .walk(tree, |tag| matches!(tag, Name::SUB | Name::SUP));
        while let Some(id) = walk.step(&self.dom) {
            if filled(&self.dom.node(id).text).is_none() && self.dom.is_leaf(id) {
                self.dom.delete(id, true);
            }
        }
        if self.options.formatting {
            let mut walk = self.dom.walk(tree, |tag| RENDERED.has(tag));
            while let Some(id) = walk.step(&self.dom) {
                self.rename(id, Name::HI, rendition(self.dom.tag(id)));
            }
        } else {
            self.dom.strip_tags(tree, |tag| RENDERED.has(tag));
        }
        self.dom.strip_tags(tree, |tag| tag == Name::Q);
        let mut walk = self.dom.walk(tree, |tag| CONVERTED.has(tag));
        while let Some(id) = walk.step(&self.dom) {
            self.convert(id);
        }
        if self.options.images {
            self.convert_images(tree);
        }
    }

    fn rename(&mut self, id: Id, tag: Name, rend: &str) {
        self.dom.clear_attributes(id);
        self.dom.set(id, Name::REND, rend.into());
        self.dom.edit(id).tag = tag;
    }

    fn convert(&mut self, id: Id) {
        let tag = self.dom.tag(id);
        if HEADINGS.has(tag) {
            let level = self.dom.names.text(tag).to_owned();
            self.rename(id, Name::HEAD, &level);
        } else if BREAKS.has(tag) {
            self.dom.edit(id).tag = Name::LB;
        } else if LISTS.has(tag) {
            self.convert_list(id);
        } else if QUOTES.has(tag) {
            self.convert_quote(id);
        } else if DELETIONS.has(tag) {
            self.dom.edit(id).tag = Name::DEL;
            self.dom.set(id, Name::REND, "overstrike".into());
        } else {
            self.dom.edit(id).tag = Name::DIV;
            for summary in self.dom.find(id, Name::SUMMARY).collect::<Vec<_>>() {
                self.dom.edit(summary).tag = Name::HEAD;
            }
        }
    }

    fn convert_list(&mut self, id: Id) {
        const ITEMS: Set = Set::of(&[Name::DD, Name::DT, Name::LI]);
        let kind = Rc::from(self.dom.names.text(self.dom.tag(id)));
        self.dom.set(id, Name::REND, kind);
        self.dom.edit(id).tag = Name::LIST;
        let mut number = 1;
        for item in self
            .dom
            .below(id)
            .filter(|id| ITEMS.has(self.dom.tag(*id)))
            .collect::<Vec<_>>()
        {
            let tag = self.dom.tag(item);
            if tag != Name::LI {
                let kind = if tag == Name::DD { "dd" } else { "dt" };
                self.dom
                    .set(item, Name::REND, format!("{kind}-{number}").into());
            }
            number += usize::from(tag == Name::DD);
            self.dom.edit(item).tag = Name::ITEM;
        }
    }

    fn convert_quote(&mut self, id: Id) {
        if self.dom.tag(id) == Name::BLOCKQUOTE {
            self.dom
                .keep_attributes(id, |attribute| attribute.name != Name::LANG);
            self.dom.edit(id).tag = Name::QUOTE;
            return;
        }
        let is_highlight = |id: &Id| self.dom.value(*id, Name::CLASS).starts_with("hljs");
        let highlights: Vec<Id> = self.dom.find(id, Name::SPAN).filter(is_highlight).collect();
        for span in &highlights {
            self.dom.clear_attributes(*span);
        }
        let first = self.dom.first(id);
        let is_code = !highlights.is_empty()
            || first.is_some_and(|first| {
                self.dom.tag(first) == Name::SPAN && self.dom.next(first).is_none()
            })
            || self
                .dom
                .text(id)
                .is_some_and(|text| CODE_SIGNS.iter().any(|sign| text.contains(sign)));
        if !is_code {
            self.dom.set(id, Name::REND, "pre".into());
        }
        self.dom.edit(id).tag = if is_code { Name::CODE } else { Name::QUOTE };
    }

    fn is_permalink(&self, id: Id) -> bool {
        let target = self.dom.value(id, Name::HREF);
        let mut classes = text::words(self.dom.value(id, Name::CLASS));
        target.starts_with('#')
            && target.len() > 1
            && classes.any(|name| matches!(name, "headerlink" | "doc-anchor"))
    }

    fn remove_permalinks(&mut self, tree: Id) {
        let mut walk = self.dom.walk(tree, |tag| HEADINGS.has(tag));
        while let Some(heading) = walk.step(&self.dom) {
            for link in self.dom.find(heading, Name::A).collect::<Vec<_>>() {
                if !self.is_permalink(link) {
                    continue;
                }
                let mut parent = self.dom.parent(link);
                self.dom.delete(link, true);
                while let Some(wrapper) =
                    parent.filter(|id| *id != heading && self.dom.is_leaf(*id))
                {
                    if filled(&self.dom.node(wrapper).text).is_some() {
                        break;
                    }
                    parent = self.dom.parent(wrapper);
                    self.dom.delete(wrapper, true);
                }
            }
        }
    }

    fn mark_links(&mut self, tree: Id) {
        let containers = Set::of(&[Name::DIV, Name::LI, Name::P]).with(if self.options.tables {
            Set::of(&[Name::TABLE])
        } else {
            Set::of(&[])
        });
        for link in self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::A)
            .collect::<Vec<_>>()
        {
            let container = self
                .dom
                .ancestors(link)
                .find(|id| containers.has(self.dom.tag(*id)));
            if container.is_some_and(|id| id != tree) {
                self.dom.edit(link).tag = Name::REF;
            }
        }
        self.dom.strip_tags(tree, |tag| tag == Name::A);
    }

    fn convert_links(&mut self, tree: Id) {
        for link in self.dom.all(tree).collect::<Vec<_>>() {
            if !matches!(self.dom.tag(link), Name::A | Name::REF) {
                continue;
            }
            self.dom.edit(link).tag = Name::REF;
            let target = self.dom.get(link, Name::HREF).cloned();
            self.dom.clear_attributes(link);
            let Some(mut target) = target.filter(|target| !target.is_empty()) else {
                continue;
            };
            if let Some(base) = self.options.url.as_ref().filter(|url| !url.is_empty()) {
                let full: Option<String> = self.call("safe_relative_url", (base, &*target));
                if let Some(full) = full.filter(|full| !full.is_empty()) {
                    target = full.into();
                }
            }
            self.dom.set(link, Name::TARGET, target);
        }
    }

    fn convert_images(&mut self, tree: Id) {
        for image in self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::IMG)
            .collect::<Vec<_>>()
        {
            if images::source(&self.dom, image).is_none() {
                let before =
                    std::iter::successors(self.dom.previous(image), |id| self.dom.previous(*id));
                let source = self
                    .dom
                    .ancestors(image)
                    .chain(before)
                    .find(|id| self.dom.tag(*id) == Name::SOURCE);
                for name in [Name::SRCSET, Name::DATA_SRCSET] {
                    let value = source.and_then(|source| self.dom.get(source, name).cloned());
                    if let Some(value) = value.filter(|value| !value.is_empty()) {
                        self.dom.set(image, name, value);
                    }
                }
            }
            self.dom.edit(image).tag = Name::GRAPHIC;
        }
        if self.options.links {
            self.move_images_out_of_links(tree);
        }
    }

    fn move_images_out_of_links(&mut self, tree: Id) {
        for link in self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::REF)
            .collect::<Vec<_>>()
        {
            let graphics: Vec<Id> = self.dom.find(link, Name::GRAPHIC).collect();
            if !graphics.is_empty() && self.dom.parent(link).is_none() {
                return self.fail();
            }
            for graphic in &graphics {
                self.move_tail_back(*graphic);
                self.dom.insert_before(link, *graphic);
            }
            if !graphics.is_empty() && !self.dom.content(link).contains(|c| !text::is_space(c)) {
                self.dom.delete(link, true);
            }
        }
    }
}
