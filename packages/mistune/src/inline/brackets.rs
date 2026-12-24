//! Links and images, `_inline/links.py`.

use super::{Inline, Item, Node, Raw, State};
use crate::links::{label_end, link};
use crate::text::{after, byte_at, part, unikey};
use crate::token::{Attrs, Kind, Link, Title, Token};

const LABEL_LENGTH: usize = 999;

/// An open bracket.
#[derive(Debug)]
struct Bracket {
    /// The index after it.
    start: usize,
    /// The number of its token.
    item: usize,
    is_image: bool,
    /// The bracket before it that is no image, by its number.
    previous_link: Option<usize>,
    is_active: bool,
    is_nested: bool,
    child_depth: usize,
}

/// All brackets of a text, and the numbers of those that are open.
#[derive(Debug, Default)]
pub struct Brackets {
    all: Vec<Bracket>,
    open: Vec<usize>,
    last_link: Option<usize>,
}

impl Brackets {
    pub fn is_open(&self) -> bool {
        !self.open.is_empty()
    }

    fn last(&mut self) -> Option<&mut Bracket> {
        self.all.get_mut(*self.open.last()?)
    }

    /// Remembers that a token with children comes after the last bracket.
    pub fn see(&mut self, depth: usize, is_autolink: bool) {
        if let Some(bracket) = self.last()
            && (!is_autolink || bracket.is_image)
        {
            bracket.child_depth = bracket.child_depth.max(depth);
        }
    }

    /// `_discard_brackets`.
    fn discard(&mut self, count: usize) {
        if count >= self.open.len() {
            self.open.clear();
            self.last_link = None;
            return;
        }
        let discarded = self.open.split_off(self.open.len() - count);
        let mut depth = 0;
        let mut link = None;
        for bracket in discarded.iter().filter_map(|&number| self.all.get(number)) {
            depth = depth.max(bracket.child_depth);
            if !bracket.is_image && link.is_none() {
                link = Some(bracket.previous_link);
            }
        }
        self.last_link = link.unwrap_or(self.last_link);
        if let Some(parent) = self.last() {
            parent.child_depth = parent.child_depth.max(depth);
        }
    }

    /// Turns off the links before a finished one.
    fn retire(&mut self) {
        let mut number = self.last_link;
        while let Some(bracket) = number.and_then(|number| self.all.get_mut(number)) {
            if !bracket.is_active {
                break;
            }
            bracket.is_active = false;
            number = bracket.previous_link;
        }
    }
}

/// `parse_link_open`.
pub fn open(state: &mut State<'_>, pos: usize, end: usize) {
    let brackets = &mut state.brackets;
    if let Some(bracket) = brackets.last() {
        bracket.is_nested = true;
    }
    let is_image = end - pos == 2;
    let number = brackets.all.len();
    brackets.all.push(Bracket {
        start: end,
        item: state.items.len(),
        is_image,
        previous_link: brackets.last_link,
        is_active: true,
        is_nested: false,
        child_depth: 0,
    });
    if !is_image {
        brackets.last_link = Some(number);
    }
    brackets.open.push(number);
    state.text(pos..end);
}

impl Inline<'_> {
    /// `parse_link_close`.
    pub(super) fn close(&mut self, state: &mut State<'_>, start: usize, end: usize) -> usize {
        let mut pos = start;
        if self.env.references.is_empty() {
            let is_link = byte_at(state.src, end) == Some(b'(');
            let literal_end = end - usize::from(is_link);
            if literal_end > pos {
                state.brackets.discard(literal_end - pos);
                self.process_text(state, Raw::Span(pos..literal_end), true);
                pos = literal_end;
            }
        }
        while pos < end {
            let Some(number) = state.brackets.open.pop() else {
                self.process_text(state, Raw::Span(pos..end), true);
                return end;
            };
            pos = self.close_one(state, number, pos).unwrap_or_else(|| {
                self.process_text(state, Raw::Span(pos..pos + 1), true);
                pos + 1
            });
        }
        pos
    }

    /// `_close_bracket`. Gives nothing if the bracket is only text.
    fn close_one(&mut self, state: &mut State<'_>, number: usize, close: usize) -> Option<usize> {
        let brackets = &mut state.brackets;
        let opener = brackets.all.get(number)?;
        let (depth, item, is_image) = (opener.child_depth, opener.item, opener.is_image);
        let is_active = opener.is_active;
        if !is_image {
            brackets.last_link = opener.previous_link;
        }
        if let Some(parent) = brackets.last() {
            parent.child_depth = parent.child_depth.max(depth);
        }
        if !is_active
            || (state.is_in_link && !is_image)
            || state.depth + depth >= self.plan.max_inline_level
        {
            return None;
        }
        let direct = (byte_at(state.src, close + 1) == Some(b'('))
            .then(|| link(state.src, close + 2, self.plan.max_inline_level))
            .flatten();
        let (link, end) = direct.or_else(|| self.reference(state, number, close))?;
        let mut children = state.items.split_off((item + 1).min(state.items.len()));
        state.items.truncate(item);
        if !is_image {
            children.iter_mut().for_each(without_link);
        }
        let (children, depth) = self.finalize(state.src, children, state.depth + 1);
        let kind = if is_image { Kind::Image } else { Kind::Link };
        let token = Token::parent(kind, children).with(Attrs::Link(Box::new(link)));
        state.push_parent(token, depth + 1, None);
        if !is_image {
            state.brackets.retire();
        }
        Some(end)
    }

    /// `_parse_reference`.
    fn reference(&self, state: &State<'_>, number: usize, close: usize) -> Option<(Link, usize)> {
        let src = state.src;
        let opener = state.brackets.all.get(number)?;
        let mut end = close + 1;
        if self.env.references.is_empty() {
            return None;
        }
        let mut label = "";
        if after(src, end).starts_with('[')
            && let Some(label_end) = label_end(src, end + 1, true)
        {
            label = part(src, end + 1..label_end);
            end = label_end + 1;
        }
        if label.is_empty() {
            label = part(src, opener.start..close);
            let is_long = label.len() > LABEL_LENGTH && label.chars().count() > LABEL_LENGTH;
            if opener.is_nested || is_long {
                return None;
            }
        }
        let key = unikey(label);
        let link = Link {
            label: Some((key.clone(), label.to_owned())),
            ..self.reference_link(&key)?
        };
        Some((link, end))
    }

    /// The address and the title that belong to a key.
    pub(super) fn reference_link(&self, key: &str) -> Option<Link> {
        let reference = self.env.references.get(key)?;
        Some(Link {
            url: reference.url.clone(),
            title: reference.title.clone().map_or(Title::None, Title::Some),
            label: None,
        })
    }
}

/// Turns an automatic link into its text.
fn without_link(item: &mut Item) {
    if let Item::Node(Node {
        autolink: Some(source),
        ..
    }) = item
    {
        *item = Item::Text {
            raw: source.clone(),
            is_active: false,
        };
    }
}
