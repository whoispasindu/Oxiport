//! `trafilatura_sequence`: runs the extractors one after the other.

use crate::content::Body;
use crate::dom::Id;
use crate::names::Name;
use crate::run::{Focus, Run};
use crate::select;
use crate::text;

const ESCALATION_MAX_LENGTH: usize = 3000;
const ESCALATION_PAGE_SHARE: f64 = 0.2;
const ESCALATION_ACCEPT_RATIO: f64 = 1.5;
const FORUM_TYPE: &str = "\"DiscussionForumPosting\"";

/// The body and the comments of a page.
pub struct Extraction {
    /// The body with its text.
    pub body: Body,
    /// The comments with their text.
    pub comments: Body,
}

/// `_DISCUSSION_FORUM_POSTING_RE.search`.
fn is_forum_script(script: &str) -> bool {
    script.split("\"@type\"").skip(1).any(|rest| {
        let Some(value) = text::lstrip(rest).strip_prefix(':').map(text::lstrip) else {
            return false;
        };
        let list = value
            .strip_prefix('[')
            .and_then(|list| list.split(']').next());
        value.starts_with(FORUM_TYPE) || list.is_some_and(|list| list.contains(FORUM_TYPE))
    })
}

impl Run<'_> {
    fn prepare(&mut self, tree: Id) -> Id {
        let copy = self.dom.copy(tree);
        let cleaned = self.clean_tree(copy);
        self.convert_tags(cleaned);
        cleaned
    }

    fn extract_and_compare(&mut self, cleaned: Id, tree: Id) -> Body {
        let found = self.extract_content(cleaned);
        if self.options.fast {
            found
        } else {
            self.compare(tree, found)
        }
    }

    fn without_comments(&mut self, tree: Id, with_lists: bool) -> Id {
        let copy = self.dom.copy(tree);
        let comments = if with_lists {
            select::removed_comments_and_lists(&self.dom, copy)
        } else {
            select::removed_comments(&self.dom, copy)
        };
        self.delete_all(comments);
        copy
    }

    /// `trafilatura_sequence`.
    pub fn extract(&mut self, tree: Id) -> Extraction {
        let is_forum = self.json_scripts(tree).any(is_forum_script);
        let precise = self.is_precise();
        self.delete_all(select::appended_articles(&self.dom, tree));
        self.delete_all(select::share_buttons(&self.dom, tree));
        if !self.options.comments && (precise || !is_forum) {
            self.delete_all(select::removed_comments_and_lists(&self.dom, tree));
        }
        let mut cleaned = self.prepare(tree);
        let mut comments = (self.dom.create(Name::BODY), String::new());
        let mut posts = None;
        if self.options.comments {
            comments = self.extract_comments(cleaned);
            if !comments.1.is_empty() && is_forum {
                posts = Some(comments.0);
                comments = (self.dom.create(Name::BODY), String::new());
                cleaned = self.prepare(tree);
            }
        }
        if precise && !is_forum {
            self.delete_all(select::removed_comments(&self.dom, cleaned));
        }
        let mut body = self.extract_and_compare(cleaned, tree);
        let has_comments = !comments.1.is_empty();
        if !precise && !self.is_enough(text::len(&body.1), 1) {
            let source = if has_comments {
                self.without_comments(tree, true)
            } else {
                tree
            };
            let rescue = self.baseline(source);
            if text::len(&rescue.1) > text::len(&body.1) {
                (body, posts) = (rescue, None);
            }
        }
        if !precise && let Some(better) = self.escalate(tree, &body.1, is_forum, has_comments) {
            (body, posts) = (better, None);
        }
        let deferred = self.deferred_lists(body.0);
        if !deferred.is_empty() {
            self.accept_deferred(&deferred);
            body.1 = self.body_text(body.0);
        }
        if let Some(posts) = posts {
            self.salvage(posts, &mut body);
        }
        Extraction { body, comments }
    }

    fn escalate(
        &mut self,
        tree: Id,
        text: &str,
        is_forum: bool,
        has_comments: bool,
    ) -> Option<Body> {
        let (is_recall, len) = (self.is_recall(), text::len(text));
        if is_recall && self.options.fast
            || len == 0
            || len >= ESCALATION_MAX_LENGTH
            || len as f64 >= ESCALATION_PAGE_SHARE * self.page_len(tree) as f64
        {
            return None;
        }
        let keeps_tree = is_forum || !self.options.comments;
        let source = if keeps_tree {
            tree
        } else {
            self.without_comments(tree, has_comments)
        };
        if !self.options.fast {
            let found = self.justext(source);
            if text::len(&found.1) > 2 * len {
                return Some(found);
            }
        }
        if is_recall {
            return None;
        }
        self.options.focus = Focus::Recall;
        let cleaned = self.prepare(source);
        let found = self.extract_and_compare(cleaned, source);
        self.options.focus = Focus::Balanced;
        let found_len = text::len(&found.1);
        let is_better =
            self.is_enough(found_len, 1) && found_len as f64 > ESCALATION_ACCEPT_RATIO * len as f64;
        is_better.then_some(found)
    }

    fn salvage(&mut self, posts: Id, body: &mut Body) {
        let texts: Vec<String> = self
            .dom
            .children(body.0)
            .map(|id| self.element_text(id))
            .collect();
        let existing = texts
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let is_missing = |id: &Id| {
            let text = self.element_text(*id);
            !text.is_empty() && !existing.contains(&text)
        };
        let missing: Vec<Id> = self.dom.children(posts).filter(is_missing).collect();
        if missing.is_empty() {
            return;
        }
        for post in missing {
            self.dom.append(body.0, post);
        }
        body.1 = self.body_text(body.0);
    }
}
