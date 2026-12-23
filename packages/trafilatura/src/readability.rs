//! The built-in copy of readability: finds the part of a page with the highest score.

use std::collections::HashMap;
use std::rc::Rc;

use crate::dom::{Attribute, Dom, Id};
use crate::flags::Flags;
use crate::names::{Name, Set};
use crate::run::{HEADINGS, Run};
use crate::text;

const MIN_LEN: usize = 25;
const NOISE: Set = Set::of(&[Name::SCRIPT, Name::STYLE, Name::FENCEDFRAME]);
const SCORED: Set = Set::of(&[Name::P, Name::PRE, Name::TD]);
const LISTS: Set = Set::of(&[Name::OL, Name::UL]);
const CONTAINERS: Set = Set::of(&[
    Name::TABLE,
    Name::UL,
    Name::DIV,
    Name::ASIDE,
    Name::HEADER,
    Name::FOOTER,
    Name::SECTION,
]);
const MINUS_THREE: Set = Set::of(&[
    Name::ADDRESS,
    Name::OL,
    Name::UL,
    Name::DL,
    Name::DD,
    Name::DT,
    Name::LI,
    Name::FORM,
    Name::ASIDE,
]);
const MINUS_FIVE: Set = HEADINGS.with(Set::of(&[Name::TH, Name::HEADER, Name::FOOTER, Name::NAV]));
const BLOCK_STARTS: [&str; 12] = [
    "address",
    "article",
    "aside",
    "audio",
    "blockquote",
    "dl",
    "div",
    "img",
    "ol",
    "p",
    "table",
    "ul",
];

/// Scores in the order in which the elements were first scored.
#[derive(Default)]
struct Scores {
    order: Vec<Id>,
    values: HashMap<Id, f64>,
}

fn attribute_weight(attribute: Option<&Attribute>) -> i32 {
    attribute.map_or(0, |attribute| {
        let weight = |groups, points| {
            if attribute.flags.any(groups) {
                points
            } else {
                0
            }
        };
        weight(Flags::POSITIVE, 25) - weight(Flags::NEGATIVE, 25)
    })
}

fn class_weight(dom: &Dom, id: Id) -> i32 {
    attribute_weight(dom.attribute(id, Name::CLASS)) + attribute_weight(dom.attribute(id, Name::ID))
}

fn first_score(dom: &Dom, id: Id) -> f64 {
    let points = match dom.tag(id) {
        Name::DIV | Name::ARTICLE => 5,
        Name::PRE | Name::TD | Name::BLOCKQUOTE => 3,
        tag if MINUS_THREE.has(tag) => -3,
        tag if MINUS_FIVE.has(tag) => -5,
        _ => 0,
    };
    f64::from(class_weight(dom, id) + points)
}

fn link_density(dom: &Dom, id: Id) -> f64 {
    let links: usize = dom
        .find(id, Name::A)
        .map(|link| dom.trimmed_len(link))
        .sum();
    if links == 0 {
        0.0
    } else {
        links as f64 / dom.trimmed_len(id).max(1) as f64
    }
}

/// Whether a dot followed by a space or by the end is in the text.
fn has_sentence_end(text: &str) -> bool {
    text.contains(". ") || text.strip_suffix('\n').unwrap_or(text).ends_with('.')
}

impl Run<'_> {
    /// The element that `Document(tree).summary()` writes, the tree is changed.
    pub fn readability(&mut self, tree: Id) -> Id {
        for id in self
            .dom
            .all(tree)
            .filter(|id| NOISE.has(self.dom.tag(*id)))
            .collect::<Vec<_>>()
        {
            self.drop(id);
        }
        self.remove_unlikely(tree);
        self.turn_blocks_into_paragraphs(tree);
        let scores = self.score(tree);
        let mut best: Option<(Id, f64)> = None;
        for id in &scores.order {
            let score = scores.values.get(id).copied().unwrap_or(0.0);
            if best.is_none_or(|(_, highest)| score > highest) {
                best = Some((*id, score));
            }
        }
        let article = match best {
            Some((id, score)) => self.collect_article(&scores, id, score),
            None => self
                .dom
                .children(tree)
                .find(|id| self.dom.tag(*id) == Name::BODY)
                .unwrap_or(tree),
        };
        self.tidy_article(article, &scores);
        article
    }

    fn drop(&mut self, id: Id) {
        if self.dom.parent(id).is_none() {
            self.fail();
        }
        self.dom.delete(id, true);
    }

    fn remove_unlikely(&mut self, tree: Id) {
        let is_unlikely = |id: &Id| {
            let has = |groups| {
                [Name::CLASS, Name::ID].iter().any(|name| {
                    self.dom
                        .attribute(*id, *name)
                        .is_some_and(|attribute| attribute.flags.any(groups))
                })
            };
            has(Flags::UNLIKELY)
                && !has(Flags::MAYBE)
                && !matches!(self.dom.tag(*id), Name::BODY | Name::HTML)
        };
        self.delete_all(self.dom.below(tree).filter(is_unlikely).collect());
    }

    fn turn_blocks_into_paragraphs(&mut self, tree: Id) {
        let is_block = |dom: &Dom, id| {
            let tag = dom.names.text(dom.tag(id));
            BLOCK_STARTS.iter().any(|start| tag.starts_with(start))
        };
        for id in self.dom.find(tree, Name::DIV).collect::<Vec<_>>() {
            if !self.dom.below(id).any(|inner| is_block(&self.dom, inner))
                && (self.dom.find(id, Name::A).next().is_none() || self.has_loose_text(id))
            {
                self.dom.edit(id).tag = Name::P;
            }
        }
        for id in self.dom.find(tree, Name::DIV).collect::<Vec<_>>() {
            if self
                .dom
                .text(id)
                .is_some_and(|text| !text::strip(text).is_empty())
            {
                let text = self.dom.edit(id).text.take();
                self.insert_paragraph(id, text, self.dom.first(id));
            }
            for child in self.dom.child_list(id).into_iter().rev() {
                if self
                    .dom
                    .tail(child)
                    .is_some_and(|tail| !text::strip(tail).is_empty())
                {
                    let tail = self.dom.edit(child).tail.take();
                    self.insert_paragraph(id, tail, self.dom.next(child));
                }
                if self.dom.tag(child) == Name::BR {
                    self.drop(child);
                }
            }
        }
    }

    fn insert_paragraph(&mut self, parent: Id, text: Option<Rc<str>>, next: Option<Id>) {
        let paragraph = self.dom.create(Name::P);
        self.dom.edit(paragraph).text = text;
        self.dom.insert(parent, paragraph, next);
    }

    fn has_loose_text(&self, id: Id) -> bool {
        let is_loose = |text: Option<&str>| {
            text.is_some_and(|text| text.contains(|c| !matches!(c, ' ' | '\t'..='\n' | '\r')))
        };
        is_loose(self.dom.text(id))
            || self
                .dom
                .children(id)
                .any(|child| is_loose(self.dom.tail(child)))
    }

    fn score(&self, tree: Id) -> Scores {
        let mut scores = Scores::default();
        for id in self
            .dom
            .all(tree)
            .filter(|id| SCORED.has(self.dom.tag(*id)))
        {
            let Some(parent) = self.dom.parent(id) else {
                continue;
            };
            let mut len = text::TrimmedLen::default();
            let mut commas = 0;
            self.dom.each_text(id, |text| {
                len.add(text);
                commas += text.matches(',').count();
            });
            if len.get() < MIN_LEN {
                continue;
            }
            let points = 2.0 + commas as f64 + (len.get() as f64 / 100.0).min(3.0);
            let above = self.dom.parent(parent);
            for (node, points) in [(Some(parent), points), (above, points / 2.0)] {
                let Some(node) = node else { continue };
                *scores.values.entry(node).or_insert_with(|| {
                    scores.order.push(node);
                    first_score(&self.dom, node)
                }) += points;
            }
        }
        for (id, score) in &mut scores.values {
            *score *= 1.0 - link_density(&self.dom, *id);
        }
        scores
    }

    fn collect_article(&mut self, scores: &Scores, best: Id, score: f64) -> Id {
        let threshold = (score * 0.2).max(10.0);
        let holder = self.dom.create(Name::BODY);
        let output = self.dom.create_in(holder, Name::DIV);
        let siblings = self
            .dom
            .parent(best)
            .map_or(vec![best], |parent| self.dom.child_list(parent));
        for id in siblings {
            let is_good = id == best
                || scores
                    .values
                    .get(&id)
                    .is_some_and(|score| *score >= threshold);
            if is_good || self.dom.tag(id) == Name::P && self.is_good_sibling(id) {
                self.dom.append(output, id);
            }
        }
        output
    }

    fn is_good_sibling(&self, id: Id) -> bool {
        let density = link_density(&self.dom, id);
        let text = self.dom.text(id).unwrap_or("");
        if text::len(text) > 80 {
            density < 0.25
        } else {
            density == 0.0 && has_sentence_end(text)
        }
    }

    fn tidy_article(&mut self, article: Id, scores: &Scores) {
        let listed = |dom: &Dom, tags: Set| {
            dom.all(article)
                .filter(|id| tags.has(dom.tag(*id)))
                .collect::<Vec<_>>()
        };
        for id in listed(&self.dom, HEADINGS) {
            if class_weight(&self.dom, id) < 0 || link_density(&self.dom, id) > 0.33 {
                self.drop(id);
            }
        }
        for id in listed(&self.dom, Set::of(&[Name::FORM, Name::TEXTAREA])) {
            self.drop(id);
        }
        for id in listed(&self.dom, Set::of(&[Name::IFRAME])) {
            if self
                .dom
                .get(id, Name::SRC)
                .is_some_and(|source| is_video(source))
            {
                self.dom.edit(id).text = Some("VIDEO".into());
            } else {
                self.drop(id);
            }
        }
        for id in listed(&self.dom, CONTAINERS).into_iter().rev() {
            let weight = class_weight(&self.dom, id);
            let score = scores.values.get(&id).copied().unwrap_or(0.0);
            if f64::from(weight) + score < 0.0 || self.is_cluttered(id, weight) {
                self.drop(id);
            }
        }
    }

    fn is_cluttered(&self, id: Id, weight: i32) -> bool {
        let dom = &self.dom;
        let (mut len, mut commas) = (text::TrimmedLen::default(), 0);
        dom.each_text(id, |text| {
            len.add(text);
            commas += text.matches(',').count();
        });
        if commas >= 10 {
            return false;
        }
        let len = len.get();
        let (mut paragraphs, mut images, mut items, mut embeds, mut inputs) = (0, 0, -100, 0, 0);
        for inner in dom.below(id) {
            match dom.tag(inner) {
                Name::P => paragraphs += 1,
                Name::IMG => images += 1,
                Name::LI => items += 1,
                Name::EMBED => embeds += 1,
                Name::INPUT => inputs += i32::from(dom.value(inner, Name::TYPE) != "hidden"),
                _ => {}
            }
        }
        if paragraphs != 0 && f64::from(images) > 1.0 + f64::from(paragraphs) * 1.3
            || items > paragraphs && !LISTS.has(dom.tag(id))
            || f64::from(inputs) > f64::from(paragraphs) / 3.0
            || len < MIN_LEN && (images == 0 || images > 2)
            || link_density(dom, id) > if weight >= 25 { 0.5 } else { 0.2 }
            || embeds == 1 && len < 75
            || embeds > 1
        {
            return true;
        }
        len == 0 && {
            let near = |step: fn(&Dom, Id) -> Option<Id>| {
                std::iter::successors(step(dom, id), |id| step(dom, *id))
                    .map(|id| dom.trimmed_len(id))
                    .find(|len| *len > 0)
            };
            near(Dom::next).unwrap_or(0) + near(Dom::previous).unwrap_or(0) <= 1000
        }
    }
}

fn is_video(source: &str) -> bool {
    let source = text::fold_all(source);
    source.match_indices("://").any(|(place, _)| {
        let (before, after) = source.split_at(place);
        let host = after.strip_prefix("://").unwrap_or(after);
        let host = host.strip_prefix("www.").unwrap_or(host);
        (before.ends_with("http") || before.ends_with("https"))
            && (host.starts_with("youtube.com") || host.starts_with("vimeo.com"))
    })
}
