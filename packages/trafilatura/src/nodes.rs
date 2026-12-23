//! `process_node` and `handle_textnode`: tidy the text of an element and decide whether to keep it.

use crate::dom::{Id, filled};
use crate::images;
use crate::names::Name;
use crate::run::{Run, trimmed};
use crate::text;

const SHARING: [&str; 19] = [
    "drucken",
    "email",
    "e-mail",
    "facebook",
    "flipboard",
    "google",
    "instagram",
    "linkedin",
    "mail",
    "pdf",
    "pinterest",
    "pocket",
    "print",
    "qq",
    "reddit",
    "twitter",
    "wechat",
    "weibo",
    "whatsapp",
];

/// `RE_FILTER.match`.
fn is_sharing(line: &str) -> bool {
    let rest = line.trim_start_matches(|c| !text::is_word(c));
    if rest.len() > 80
        || !rest.starts_with(
            |c| matches!(text::fold(c), 'd'..='g' | 'i' | 'l' | 'm' | 'p'..='r' | 't' | 'w' | 'x'),
        )
    {
        return false;
    }
    let rest = text::fold_all(rest);
    SHARING.contains(&&*rest)
        || matches!(&*rest, "xing" | "mehr zum thema" | "mehr zum thema:")
        || rest
            .strip_prefix("more on this")
            .is_some_and(|rest| text::len(rest) <= 8)
}

impl Run<'_> {
    /// `textfilter`: whether the text of an element is not worth keeping.
    fn is_unwanted(&self, id: Id) -> bool {
        let node = self.dom.node(id);
        let Some(text) = node.text.as_ref().or(node.tail.as_ref()) else {
            return true;
        };
        !text.contains(|c| !text::is_space(c)) || text::lines(text).any(is_sharing)
    }

    /// `duplicate_test`, which counts the text in Python.
    fn is_duplicate(&self, id: Id) -> bool {
        self.options.deduplicate
            && self
                .call("is_duplicate", (text::trim(&self.dom.spaced_content(id)),))
                .unwrap_or(false)
    }

    /// `handle_textnode`.
    pub fn handle_textnode(
        &mut self,
        id: Id,
        comments_fix: bool,
        preserve_spaces: bool,
    ) -> Option<Id> {
        let (tag, is_leaf) = (self.dom.tag(id), self.dom.is_leaf(id));
        if tag == Name::GRAPHIC && images::source(&self.dom, id).is_some() {
            return Some(id);
        }
        let node = self.dom.node(id);
        let (has_text, has_tail) = (filled(&node.text).is_some(), filled(&node.tail).is_some());
        let is_empty = is_leaf && !has_text && !has_tail;
        if tag == Name::DONE || is_empty && (comments_fix || !self.separates_inline(id)) {
            return None;
        }
        let node = self.dom.edit(id);
        if !comments_fix && tag == Name::LB {
            if !preserve_spaces {
                node.tail = trimmed(node.tail.as_ref());
            }
            return Some(id);
        }
        if !has_text && is_leaf {
            node.text = node.tail.replace("".into());
            if comments_fix && tag == Name::LB {
                node.tag = Name::P;
            }
        }
        if !preserve_spaces {
            node.text = trimmed(node.text.as_ref());
            if filled(&node.tail).is_some() {
                node.tail = trimmed(node.tail.as_ref());
            }
        }
        let is_bare = filled(&node.text).is_none();
        if is_bare && self.is_unwanted(id) || self.is_duplicate(id) {
            None
        } else {
            Some(id)
        }
    }

    /// `process_node`.
    pub fn process_node(&mut self, id: Id) -> Option<Id> {
        let is_leaf = self.dom.is_leaf(id);
        let node = self.dom.edit(id);
        let is_empty = is_leaf && filled(&node.text).is_none() && filled(&node.tail).is_none();
        if node.tag == Name::DONE || is_empty {
            return None;
        }
        (node.text, node.tail) = (trimmed(node.text.as_ref()), trimmed(node.tail.as_ref()));
        if node.tag != Name::LB && node.text.is_none() && is_leaf {
            node.text = node.tail.take();
        }
        let has_any = node.text.is_some() || node.tail.is_some();
        if has_any && (self.is_unwanted(id) || self.is_duplicate(id)) {
            None
        } else {
            Some(id)
        }
    }
}
