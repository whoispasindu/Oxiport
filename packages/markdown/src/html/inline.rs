//! Inline tags that wait for their end tag. A comment inside them is no block.

use std::collections::HashMap;

use super::blank_line;
use crate::chars::is_space;
use crate::text::{after, lstrip, part, rstrip};

/// The open tags, and the end tags in the paragraph that was searched last.
#[derive(Debug, Default)]
pub struct OpenTags {
    names: Vec<String>,
    /// How often each name is open.
    counts: HashMap<String, usize>,
    /// The part of the paragraph that comes after the last comment.
    span: Option<(usize, usize)>,
    /// Where the last end tag of each name is.
    ends: HashMap<String, usize>,
    /// The names in `ends` that are not passed yet, the last end tag first.
    ahead: Vec<String>,
    /// How many of the names in `ahead` are open.
    closed: usize,
}

impl OpenTags {
    pub fn open(&mut self, name: &str) {
        self.names.push(name.to_owned());
        let count = self.counts.entry(name.to_owned()).or_default();
        *count += 1;
        if *count == 1 && self.is_ahead(name) {
            self.closed += 1;
        }
    }

    /// Closes a tag and those that were opened after it.
    pub fn close(&mut self, name: &str) {
        if !self.is_open(name) {
            return;
        }
        while let Some(last) = self.names.pop() {
            let count = self.counts.entry(last.clone()).or_default();
            *count = count.saturating_sub(1);
            if *count == 0 && self.is_ahead(&last) {
                self.closed = self.closed.saturating_sub(1);
            }
            if last == name {
                return;
            }
        }
    }

    pub fn clear(&mut self) {
        self.names.clear();
        self.counts.clear();
        self.closed = 0;
    }

    /// Whether an open tag is closed after an index, in the same paragraph.
    pub fn is_closed_after(&mut self, source: &str, at: usize) -> bool {
        if self.names.is_empty() {
            return false;
        }
        let end = match self.span {
            Some((start, end)) if (start..=end).contains(&at) => end,
            _ => self.search(source, at),
        };
        while let Some(name) = self.ahead.pop_if(|name| self.ends.get(name) < Some(&at)) {
            if self.is_open(&name) {
                self.closed = self.closed.saturating_sub(1);
            }
        }
        self.span = Some((at, end));
        self.closed > 0
    }

    /// Finds the end tags of a paragraph. Gives the end of the paragraph.
    fn search(&mut self, source: &str, at: usize) -> usize {
        let rest = after(source, at);
        let rest = part(rest, 0..blank_line(rest).unwrap_or(rest.len()));
        self.ends.clear();
        for (index, _) in rest.match_indices("</") {
            if let Some(name) = end_name(after(rest, index + 2)) {
                self.ends.insert(name, at + index);
            }
        }
        self.ahead = self.ends.keys().cloned().collect();
        self.ahead
            .sort_by_key(|name| std::cmp::Reverse(self.ends.get(name).copied()));
        self.closed = self.ahead.iter().filter(|name| self.is_open(name)).count();
        at + rest.len()
    }

    fn is_open(&self, name: &str) -> bool {
        self.counts.get(name).is_some_and(|&count| count > 0)
    }

    fn is_ahead(&self, name: &str) -> bool {
        self.span
            .is_some_and(|(start, _)| self.ends.get(name) >= Some(&start))
    }
}

/// The name in an end tag, from behind its `</` on.
fn end_name(text: &str) -> Option<String> {
    let text = lstrip(text);
    let name = rstrip(part(text, 0..text.find(['/', '>'])?));
    let is_right = !name.is_empty() && !name.contains(is_space);
    (is_right && lstrip(after(text, name.len())).starts_with('>'))
        .then(|| name.to_ascii_lowercase())
}
