//! `baseline` and `html2txt`: simple extractions for pages where the others find little.

use crate::content::Body;
use crate::dom::{Dom, Id};
use crate::names::{Name, Set};
use crate::run::{HEADINGS, Run};
use crate::select;
use crate::text;

const HOOKS: [&str; 7] = [
    "articleBody",
    "reviewBody",
    "recipeInstructions",
    "acceptedAnswer",
    "\"Product\"",
    "\"VideoObject\"",
    "\"HowTo\"",
];
const BLOCKS: Set = HEADINGS.with(Set::of(&[
    Name::ADDRESS,
    Name::ARTICLE,
    Name::ASIDE,
    Name::BLOCKQUOTE,
    Name::BR,
    Name::DD,
    Name::DIV,
    Name::DL,
    Name::DT,
    Name::FIGCAPTION,
    Name::FIGURE,
    Name::FOOTER,
    Name::FORM,
    Name::HEADER,
    Name::HR,
    Name::LI,
    Name::MAIN,
    Name::NAV,
    Name::OL,
    Name::P,
    Name::PRE,
    Name::SECTION,
    Name::SUMMARY,
    Name::TABLE,
    Name::TD,
    Name::TH,
    Name::TR,
    Name::UL,
]));
const SCRAPED: Set = Set::of(&[
    Name::BLOCKQUOTE,
    Name::CODE,
    Name::P,
    Name::PRE,
    Name::Q,
    Name::QUOTE,
]);
const MIN_CONTENT_LENGTH: usize = 100;
const MIN_DUPLICATE_LENGTH: usize = 50;
const DEDUPE_SCAN_CAP: usize = 200_000;

/// Call a function with the pieces of `_spaced_text`, without what `basic_cleaning` removes if asked.
fn each_spaced(dom: &Dom, top: Id, cleaned: bool, mut call: impl FnMut(&str)) {
    let mut is_block = BLOCKS.has(dom.tag(top));
    let mut add = |piece: Option<&str>, is_block: bool, is_new: bool| {
        if is_block && is_new {
            call(" ");
        }
        let piece = piece.unwrap_or("");
        if is_block {
            call(&text::clean(piece))
        } else {
            call(piece)
        }
    };
    add(dom.text(top), is_block, true);
    let mut current = dom.first(top);
    while let Some(id) = current {
        let is_noise = cleaned && select::is_basic_noise(dom, id);
        if !is_noise {
            is_block = BLOCKS.has(dom.tag(id));
            add(dom.text(id), is_block, true);
        }
        current = dom.first(id).filter(|_| !is_noise);
        let (mut up, mut is_kept) = (id, !is_noise);
        while current.is_none() && up != top {
            if is_kept {
                is_block = BLOCKS.has(dom.tag(up));
            }
            add(dom.tail(up), is_block, is_kept);
            is_kept = true;
            current = dom.next(up);
            if current.is_none() {
                let Some(parent) = dom.parent(up) else { return };
                up = parent;
            }
        }
    }
}

/// `block_text`.
fn block_text(dom: &Dom, id: Id) -> String {
    let mut out = String::new();
    each_spaced(dom, id, false, |piece| out.push_str(piece));
    text::trim(&out)
}

impl Run<'_> {
    /// `len(html2txt(tree))`.
    pub fn page_len(&self, tree: Id) -> usize {
        let body = self.dom.find(tree, Name::BODY).next().unwrap_or(tree);
        let mut len = text::TrimmedLen::default();
        each_spaced(&self.dom, body, true, |piece| len.add(piece));
        len.get()
    }

    /// The JSON-LD texts of a page.
    pub fn json_scripts(&self, tree: Id) -> impl Iterator<Item = &str> {
        let scripts = self.dom.find(tree, Name::SCRIPT);
        let scripts = scripts.filter(|id| self.dom.value(*id, Name::TYPE) == "application/ld+json");
        scripts.filter_map(|id| self.dom.text(id))
    }

    fn embedded_texts(&self, tree: Id) -> (Vec<String>, Vec<String>) {
        let scripts: Vec<&str> = self
            .json_scripts(tree)
            .filter(|script| HOOKS.iter().any(|hook| script.contains(hook)))
            .collect();
        let node = self
            .dom
            .find(tree, Name::DIV)
            .find(|id| self.dom.value(*id, Name::ID) == "data-preloaded");
        let preloaded = node.map(|id| self.dom.value(id, Name::DATA_PRELOADED));
        if scripts.is_empty() && preloaded.is_none() {
            return Default::default();
        }
        self.call("embedded_texts", (scripts, preloaded))
            .unwrap_or_default()
    }

    fn attempt(&mut self, texts: impl IntoIterator<Item = String>, dedupe: bool) -> Option<Body> {
        let body = self.dom.create(Name::BODY);
        let (mut all, mut len) = (String::new(), 0);
        for text in texts {
            let text = text::clean(&text);
            let text_len = text::len(&text);
            let is_repeated = || {
                dedupe
                    && text_len > MIN_DUPLICATE_LENGTH
                    && len <= DEDUPE_SCAN_CAP
                    && all.contains(&*text)
            };
            if text.is_empty() || is_repeated() {
                continue;
            }
            let paragraph = self.dom.create_in(body, Name::P);
            self.dom.edit(paragraph).text = Some(text.as_ref().into());
            if !all.is_empty() {
                all.push('\n');
                len += 1;
            }
            all.push_str(&text);
            len += text_len;
        }
        (len > MIN_CONTENT_LENGTH).then_some((body, all))
    }

    /// `baseline`.
    pub fn baseline(&mut self, tree: Id) -> Body {
        const ARTICLE: Set = Set::of(&[Name::ARTICLE]);
        let (bodies, teasers) = self.embedded_texts(tree);
        if let Some(found) = self.attempt(bodies, true) {
            return found;
        }
        let tree = self.dom.copy(tree);
        self.delete_all(
            self.dom
                .below(tree)
                .filter(|id| select::is_basic_noise(&self.dom, *id))
                .collect(),
        );
        let dom = &self.dom;
        let articles = dom
            .find(tree, Name::ARTICLE)
            .filter(|id| !dom.is_inside(*id, ARTICLE));
        let articles = articles
            .map(|id| block_text(dom, id))
            .map(|text| (text::len(&text), text));
        let articles: Vec<(usize, String)> = articles
            .filter(|(len, _)| *len > MIN_CONTENT_LENGTH)
            .collect();
        if let Some(longest) = articles.iter().map(|(len, _)| *len).max() {
            let texts = articles
                .into_iter()
                .filter(|(len, _)| len * 5 >= longest)
                .map(|(_, text)| text);
            if let Some(found) = self.attempt(texts, false) {
                return found;
            }
        }
        let dom = &self.dom;
        let scraped = dom
            .all(tree)
            .filter(|id| SCRAPED.has(dom.tag(*id)) && !dom.is_inside(*id, SCRAPED));
        let paragraphs: Vec<String> = scraped.map(|id| block_text(dom, id)).collect();
        if let Some(found) = self.attempt(paragraphs, true) {
            return found;
        }
        let teaser = self.attempt(teasers, true);
        let result = self.dom.create(Name::BODY);
        let Some(source) = self.dom.find(tree, Name::BODY).next() else {
            return teaser.unwrap_or((result, String::new()));
        };
        let mut lines = Vec::new();
        self.dom
            .each_text(source, |text| lines.push(text::trim(text)));
        lines.retain(|line| !line.is_empty());
        let all = text::clean(&lines.join("\n")).into_owned();
        let paragraph = self.dom.create_in(result, Name::P);
        self.dom.edit(paragraph).text = Some(all.as_str().into());
        match teaser {
            Some(teaser) if text::len(&all) < text::len(&teaser.1) => teaser,
            _ => (result, all),
        }
    }
}
