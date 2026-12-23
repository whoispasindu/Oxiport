//! Compares the own extraction with readability and jusText.

use std::collections::HashSet;
use std::rc::Rc;

use crate::content::Body;
use crate::dom::Id;
use crate::names::{Name, Set};
use crate::run::{Focus, Run};
use crate::text;
use crate::wire;

const JUSTEXT_OVERRIDE_RATIO: usize = 3;
const UNCLEAN: Set = Set::of(&[
    Name::ASIDE,
    Name::AUDIO,
    Name::BUTTON,
    Name::FENCEDFRAME,
    Name::FIELDSET,
    Name::FIGURE,
    Name::FOOTER,
    Name::IFRAME,
    Name::INPUT,
    Name::LABEL,
    Name::LINK,
    Name::NAV,
    Name::NOINDEX,
    Name::NOSCRIPT,
    Name::OBJECT,
    Name::OPTION,
    Name::SELECT,
    Name::SOURCE,
    Name::SVG,
    Name::TIME,
]);
const TEI_TAGS: Set = Set::of(&[
    Name::AB,
    Name::BODY,
    Name::CELL,
    Name::CODE,
    Name::DEL,
    Name::DIV,
    Name::GRAPHIC,
    Name::HEAD,
    Name::HI,
    Name::ITEM,
    Name::LB,
    Name::LIST,
    Name::P,
    Name::QUOTE,
    Name::REF,
    Name::ROW,
    Name::TABLE,
]);

impl Run<'_> {
    /// `compare_extraction`.
    pub fn compare(&mut self, tree: Id, (mut body, mut text): Body) -> Body {
        let mut len = text::len(&text);
        if self.is_recall() && !self.is_at_most(len, 10) {
            return (body, text);
        }
        let raw = self.dom.copy(tree);
        if self.is_precise() {
            self.prune_noise(raw, false);
        }
        let summary = self.readability(raw);
        let algo = if self.is_surely_worse(summary, body, len) {
            None
        } else {
            self.reparse(summary)
        };
        let algo_text = algo
            .map(|algo| text::trim(&self.dom.content(algo)))
            .unwrap_or_default();
        let mut use_algo = false;
        if let Some(algo) = algo
            && self.prefers_readability(body, algo, &algo_text, len)
        {
            (body, text, use_algo) = (algo, algo_text, true);
            len = text::len(&text);
        }
        let is_unclean = self.dom.below(body).any(|id| UNCLEAN.has(self.dom.tag(id)));
        if is_unclean || !self.is_enough(len, 1) {
            let copy = self.dom.copy(tree);
            let cleaned = self.clean_tree(copy);
            let (other, other_text) = self.justext(cleaned);
            let other_len = text::len(&other_text);
            let is_better = other_len > len
                || is_unclean
                    && len <= JUSTEXT_OVERRIDE_RATIO * other_len
                    && !(self.options.images
                        && self.dom.find(body, Name::GRAPHIC).next().is_some());
            if other_len > 0 && is_better {
                (body, text, use_algo) = (other, other_text, false);
            }
        }
        if use_algo {
            body = self.clean_tree(body);
            self.html_bodies.push(body);
            self.convert_markup(body);
            text = text::trim(&self.dom.spaced_content(body));
        }
        (body, text)
    }

    fn is_at_most(&self, len: usize, factor: i64) -> bool {
        len as i64 <= self.options.min_extracted.saturating_mul(factor)
    }

    /// Whether `prefers_readability` is false for all that lxml can make of the summary: its text cannot get longer
    /// than the text that is written, with all special characters counted as entities.
    fn is_surely_worse(&self, summary: Id, body: Id, len: usize) -> bool {
        let mut longest = text::TrimmedLen::default();
        let mut entities = 0;
        let mut add = |text: &str| {
            longest.add(text);
            entities += text.matches(['&', '<', '>', '\r']).count();
        };
        self.dom.each_text(summary, &mut add);
        add(self.dom.tail(summary).unwrap_or(""));
        let max = longest.get() + 4 * entities;
        let is_near = if self.is_recall() {
            2 * max <= 3 * len && self.dom.find(body, Name::HEAD).next().is_some()
        } else {
            max <= 2 * len
        };
        longest.get() > 0
            && is_near
            && (self.is_at_most(max, 2) || !self.lacks_paragraphs(body))
            && {
                let mut below = self.dom.all(summary);
                below.all(|id| self.has_plain_names(id))
            }
    }

    fn lacks_paragraphs(&self, body: Id) -> bool {
        let dom = &self.dom;
        !dom.find(body, Name::P).any(|id| dom.holds_any_text(id))
            || dom.find(body, Name::TABLE).count() > dom.find(body, Name::P).count()
    }

    fn reparse(&mut self, summary: Id) -> Option<Id> {
        let mut source = wire::write(&self.dom, summary);
        wire::encode(&mut source, self.dom.tail(summary).unwrap_or(""), false);
        let (source, tail): (String, Option<String>) = self.call("reparse", (source,))?;
        let tree = wire::read(&mut self.dom, &source);
        match tree {
            Some(tree) => {
                self.dom.edit(tree).tail = tail.map(Rc::from);
                self.html_bodies.push(tree);
            }
            None => self.fail(),
        }
        tree
    }

    fn prefers_readability(&self, body: Id, algo: Id, algo_text: &str, len: usize) -> bool {
        const HEADS: Set = Set::of(&[Name::H2, Name::H3, Name::H4]);
        let algo_len = text::len(algo_text);
        if algo_len == 0 || algo_len == len || len > 2 * algo_len {
            return false;
        }
        let (dom, is_json) = (&self.dom, algo_text.starts_with('{'));
        len == 0
            || algo_len > 2 * len && !is_json
            || !self.is_at_most(algo_len, 2) && self.lacks_paragraphs(body)
            || self.options.focus == Focus::Recall
                && (algo_len as f64 > 1.5 * len as f64 && !is_json
                    || dom.find(body, Name::HEAD).next().is_none()
                        && dom.all(algo).any(|id| HEADS.has(dom.tag(id)))
                        && algo_len > len)
    }

    /// `convert_markup`.
    pub fn convert_markup(&mut self, tree: Id) {
        let keep_links = self.options.links;
        self.dom.strip_tags(tree, |tag| {
            tag == Name::SPAN || tag == Name::A && !keep_links
        });
        self.convert_tags(tree);
        for image in self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::GRAPHIC)
            .collect::<Vec<_>>()
        {
            if !self.refine_image(image) {
                self.dom.delete(image, true);
            }
        }
        let mut seen = HashSet::new();
        for row in self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::TR)
            .collect::<Vec<_>>()
        {
            let heads: Vec<Id> = self
                .dom
                .children(row)
                .filter(|id| self.dom.tag(*id) == Name::TH)
                .collect();
            if !heads.is_empty() && seen.insert(self.dom.parent(row)) {
                for head in heads {
                    self.dom.set(head, Name::ROLE, "head".into());
                }
            }
        }
        for id in self.dom.all(tree).collect::<Vec<_>>() {
            match self.dom.tag(id) {
                Name::TR => self.dom.edit(id).tag = Name::ROW,
                Name::TD | Name::TH => self.dom.edit(id).tag = Name::CELL,
                _ => {}
            }
        }
        self.dom.strip_tags(tree, |tag| !TEI_TAGS.has(tag));
    }
}
