//! Emphasis, `_inline/emphasis.py`.

use std::collections::HashMap;

use super::{Item, Node, Raw};
use crate::chars::{is_alnum, is_space};
use crate::text::{byte_at, entity_length, run};
use crate::token::{Body, Kind, Token};

/// A run of `*` or `_`.
#[derive(Debug)]
struct Delimiter {
    /// The number of its part.
    part: usize,
    marker: u8,
    length: usize,
    can_open: bool,
    can_close: bool,
    first_length: usize,
}

/// A part of a text, and the number of the part after it.
#[derive(Debug)]
struct Part {
    item: Option<Item>,
    next: usize,
}

/// Turns the pieces of a text into tokens. Also gives how many tokens with children are inside each other.
pub fn finalize(
    src: &str,
    items: Vec<Item>,
    is_enabled: bool,
    most_levels: usize,
) -> (Vec<Token>, usize) {
    let items = coalesce(src, items);
    if !is_enabled || !items.iter().any(|item| has_marker(src, item)) {
        return tokens(src, items);
    }
    let mut state = Run::split(src, items, most_levels);
    state.process();
    let mut merged = Merger::new(src, false);
    let mut place = 0;
    while let Some(part) = state.parts.get_mut(place) {
        place = part.next;
        if let Some(item) = part.item.take() {
            merged.add(item);
        }
    }
    tokens(src, merged.finish())
}

fn has_marker(src: &str, item: &Item) -> bool {
    match item {
        Item::Text {
            raw,
            is_active: true,
        } => raw.get(src).contains(['*', '_']),
        _ => false,
    }
}

fn tokens(src: &str, items: Vec<Item>) -> (Vec<Token>, usize) {
    let mut most = 0;
    let tokens = items.into_iter().map(|item| match item {
        Item::Text { raw, .. } => Token::raw(Kind::Text, raw.get(src)),
        Item::Node(node) => {
            most = most.max(node.depth);
            node.token
        }
    });
    (tokens.collect(), most)
}

/// Joins the texts that come after each other.
struct Merger<'s> {
    src: &'s str,
    /// Whether it matters which texts can be emphasis.
    has_modes: bool,
    made: Vec<Item>,
    /// The end of the text that was added last.
    ends_with_and: bool,
}

impl<'s> Merger<'s> {
    fn new(src: &'s str, has_modes: bool) -> Self {
        Self {
            src,
            has_modes,
            made: Vec::new(),
            ends_with_and: false,
        }
    }

    fn add(&mut self, item: Item) {
        let Item::Text { raw, is_active } = item else {
            self.made.push(item);
            return;
        };
        let text = raw.get(self.src);
        if text.is_empty() && !self.has_modes {
            return;
        }
        let is_entity = self.ends_with_and && entity_length(text).is_some();
        let ends_with_and = text.ends_with('&');
        match self.made.last_mut() {
            Some(Item::Text {
                raw: last,
                is_active: before,
            }) if !is_entity && (!self.has_modes || *before == is_active) => {
                join(self.src, last, &raw);
            }
            _ => self.made.push(Item::Text { raw, is_active }),
        }
        self.ends_with_and = ends_with_and;
    }

    fn finish(self) -> Vec<Item> {
        self.made
    }
}

fn join(src: &str, last: &mut Raw, next: &Raw) {
    match (&mut *last, next) {
        (Raw::Span(last), Raw::Span(next)) if last.end == next.start => last.end = next.end,
        (Raw::Owned(last), next) => last.push_str(next.get(src)),
        (Raw::Span(_), next) => {
            let mut text = last.get(src).to_owned();
            text.push_str(next.get(src));
            *last = Raw::Owned(text);
        }
    }
}

/// `_coalesce_emphasis_text`.
fn coalesce(src: &str, items: Vec<Item>) -> Vec<Item> {
    if items.len() < 2 {
        return items;
    }
    let mut merger = Merger::new(src, true);
    for item in items {
        merger.add(item);
    }
    merger.finish()
}

/// Whether a run between two characters can open or close emphasis.
fn flanking(before: char, after: char, marker: u8) -> (bool, bool) {
    if marker == b'_' && is_alnum(before) && is_alnum(after) {
        return (false, false);
    }
    let is_mark = |letter| !is_space(letter) && !is_alnum(letter);
    let opens = !is_space(after) && (!is_mark(after) || is_space(before) || is_mark(before));
    let closes = !is_space(before) && (!is_mark(before) || is_space(after) || is_mark(after));
    (opens, closes)
}

/// The text of a piece for the runs next to it.
fn edge(src: &str, item: &Item, is_first: bool) -> Option<char> {
    match item {
        Item::Text { raw, .. } if is_first => raw.get(src).chars().next(),
        Item::Text { raw, .. } => raw.get(src).chars().next_back(),
        Item::Node(node) => match node.token.kind {
            Kind::SoftBreak | Kind::LineBreak => Some('\n'),
            _ => Some('\u{fffc}'),
        },
    }
}

/// All parts of a text and the runs in it.
struct Run<'s> {
    src: &'s str,
    parts: Vec<Part>,
    delimiters: Vec<Delimiter>,
    /// The next delimiter that is not used up, for each delimiter.
    next: Vec<usize>,
    most_levels: usize,
}

impl<'s> Run<'s> {
    /// `_split_text_token` for all pieces.
    fn split(src: &'s str, items: Vec<Item>, most_levels: usize) -> Self {
        let mut firsts = vec!['\n'; items.len()];
        let mut first = '\n';
        for (place, item) in firsts.iter_mut().zip(&items).rev() {
            *place = first;
            first = edge(src, item, true).unwrap_or(first);
        }
        let mut made = Self {
            src,
            parts: Vec::new(),
            delimiters: Vec::new(),
            next: Vec::new(),
            most_levels,
        };
        let mut before = '\n';
        for (item, after) in items.into_iter().zip(firsts) {
            let last = edge(src, &item, false).unwrap_or(before);
            match item {
                Item::Text {
                    raw,
                    is_active: true,
                } => made.split_text(&raw, before, after),
                item => made.push(item),
            }
            before = last;
        }
        made.next = (0..=made.delimiters.len()).collect();
        made
    }

    fn push(&mut self, item: Item) {
        let next = self.parts.len() + 1;
        self.parts.push(Part {
            item: Some(item),
            next,
        });
    }

    fn split_text(&mut self, raw: &Raw, mut before: char, after: char) {
        let text = raw.get(self.src);
        let is_marker = |byte: u8| matches!(byte, b'*' | b'_');
        let mut pos = 0;
        while let Some(marker) = byte_at(text, pos) {
            let is_run = is_marker(marker);
            let end = pos
                + run(text, pos, |byte| {
                    if is_run {
                        byte == marker
                    } else {
                        !is_marker(byte)
                    }
                });
            if is_run {
                let next = text.get(end..).and_then(|rest| rest.chars().next());
                let (can_open, can_close) = flanking(before, next.unwrap_or(after), marker);
                if can_open || can_close {
                    self.delimiters.push(Delimiter {
                        part: self.parts.len(),
                        marker,
                        length: end - pos,
                        can_open,
                        can_close,
                        first_length: end - pos,
                    });
                }
            }
            before = crate::text::char_before(text, end).unwrap_or(before);
            self.push(Item::Text {
                raw: raw.slice(self.src, pos..end),
                is_active: true,
            });
            pos = end;
        }
    }

    /// `_process_emphasis_delimiters`.
    fn process(&mut self) {
        let mut place = 0;
        let mut bottoms: HashMap<(u8, usize, bool), usize> = HashMap::new();
        while let Some(closer) = self.delimiters.get(place) {
            if !closer.can_close || closer.length == 0 {
                place += 1;
                continue;
            }
            let key = (closer.marker, closer.length % 3, closer.can_open);
            let bottom = bottoms.get(&key).copied().unwrap_or_default();
            let Some(opener) = self.find_opener(place, closer, bottom) else {
                bottoms.insert(key, place);
                place += 1;
                continue;
            };
            match self.connect(opener, place) {
                Some(true) => place = opener.max(bottom),
                _ => place += 1,
            }
        }
    }

    /// `_find_emphasis_opener`.
    fn find_opener(&self, place: usize, closer: &Delimiter, bottom: usize) -> Option<usize> {
        let before = self.delimiters.get(bottom..place)?;
        let found = before.iter().rposition(|opener| {
            opener.marker == closer.marker
                && opener.can_open
                && opener.length > 0
                && can_match(opener, closer)
        })?;
        Some(bottom + found)
    }

    fn text_length(&self, part: usize) -> usize {
        match self.parts.get(part) {
            Some(Part {
                item: Some(Item::Text { raw, .. }),
                ..
            }) => raw.get(self.src).len(),
            _ => 0,
        }
    }

    /// The parts between two others, if they can be inside a new token. Also gives their depth.
    fn between(&self, first: usize, last: usize) -> Option<(Vec<usize>, usize)> {
        let mut inside = Vec::new();
        let mut depth = 0;
        let mut has_content = false;
        let mut place = self.parts.get(first)?.next;
        while place < last {
            let part = self.parts.get(place)?;
            match &part.item {
                Some(Item::Node(node)) => {
                    depth = depth.max(node.depth);
                    has_content = true;
                }
                _ => has_content |= self.text_length(place) > 0,
            }
            inside.push(place);
            place = part.next;
        }
        (has_content && depth < self.most_levels).then_some((inside, depth))
    }

    /// Makes a token of two delimiters. Gives whether the search goes on from the first one.
    fn connect(&mut self, opener_place: usize, closer_place: usize) -> Option<bool> {
        let opener = self.delimiters.get(opener_place)?;
        let closer = self.delimiters.get(closer_place)?;
        let (first, last) = (opener.part, closer.part);
        let shortest = self.text_length(first).min(self.text_length(last));
        let used = 2.min(opener.length).min(closer.length).min(shortest);
        if used == 0 {
            return None;
        }
        let (inside, depth) = self.between(first, last)?;
        let kind = if used == 2 {
            Kind::Strong
        } else {
            Kind::Emphasis
        };
        let children = inside.iter().filter_map(|&place| {
            let item = self.parts.get_mut(place)?.item.take()?;
            Some(match item {
                Item::Text { raw, .. } => Token::raw(Kind::Text, raw.get(self.src)),
                Item::Node(node) => node.token,
            })
        });
        let token = Token {
            body: Body::Children(children.collect()),
            ..Token::new(kind)
        };
        let place = *inside.first()?;
        if let Some(part) = self.parts.get_mut(place) {
            part.next = last;
            part.item = Some(Item::Node(Node {
                token,
                depth: depth + 1,
                autolink: None,
            }));
        }
        if inside.len() > 1 {
            self.retire(opener_place + 1, closer_place);
        }
        self.shorten(opener_place, used, false);
        self.shorten(closer_place, used, true);
        let can_open = self.delimiters.get(opener_place)?.can_open;
        Some(can_open || self.delimiters.get(closer_place)?.can_close)
    }

    /// Takes away the used characters of a run.
    fn shorten(&mut self, place: usize, used: usize, is_closer: bool) {
        let Some(delimiter) = self.delimiters.get_mut(place) else {
            return;
        };
        delimiter.length -= used;
        if delimiter.length == 0 {
            if is_closer {
                delimiter.can_close = false;
            } else {
                delimiter.can_open = false;
            }
        }
        let is_empty = delimiter.length == 0;
        if let Some(Part {
            item: Some(Item::Text { raw, .. }),
            ..
        }) = self.parts.get_mut(delimiter.part)
        {
            let length = raw.get(self.src).len();
            let kept = if is_closer {
                used..length
            } else {
                0..length - used
            };
            *raw = raw.slice(self.src, kept);
        }
        if is_empty {
            self.skip(place);
        }
    }

    /// `_DelimiterIndex.deactivate_range`.
    fn retire(&mut self, start: usize, end: usize) {
        let mut place = self.next_active(start);
        while place < end {
            if let Some(delimiter) = self.delimiters.get_mut(place) {
                delimiter.length = 0;
            }
            self.skip(place);
            place = self.next_active(place);
        }
    }

    fn skip(&mut self, place: usize) {
        let next = self.next_active(place + 1);
        if let Some(entry) = self.next.get_mut(place) {
            *entry = next;
        }
    }

    /// The first delimiter from a place on that is not used up.
    fn next_active(&mut self, place: usize) -> usize {
        let mut root = place;
        while let Some(&next) = self.next.get(root)
            && next != root
        {
            root = next;
        }
        let mut place = place;
        while let Some(entry) = self.next.get_mut(place)
            && *entry != root
            && *entry != place
        {
            place = std::mem::replace(entry, root);
        }
        root
    }
}

/// `_can_match_emphasis_delimiters`.
fn can_match(opener: &Delimiter, closer: &Delimiter) -> bool {
    let (first, last) = (opener.first_length, closer.first_length);
    !(opener.can_close || closer.can_open)
        || !(first + last).is_multiple_of(3)
        || (first.is_multiple_of(3) && last.is_multiple_of(3))
}
