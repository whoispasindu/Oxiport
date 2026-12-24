//! Abbreviations in texts, `plugins/abbr.py`.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use super::{Item, Raw, State};
use crate::env::{Dict, Env, Key};
use crate::shared::Shared;
use crate::text::{after, part};
use crate::token::{Attrs, Kind, Token};

/// Finds abbreviations. It knows those that were there when the first text needed it.
#[derive(Clone, Debug)]
pub struct Matcher {
    /// The abbreviations by their first letter, the longest first.
    by_first: HashMap<char, Vec<String>>,
    /// All of them, in the order in which the original looks for them.
    pub keys: Vec<String>,
}

impl Matcher {
    fn new(abbreviations: &Dict<Arc<Shared>>) -> Self {
        let mut keys: Vec<String> = abbreviations
            .items()
            .iter()
            .map(|(key, _)| key.clone())
            .collect();
        keys.sort_by_key(|key| Reverse(key.chars().count()));
        let mut by_first: HashMap<char, Vec<String>> = HashMap::new();
        for key in &keys {
            if let Some(first) = key.chars().next() {
                by_first.entry(first).or_default().push(key.clone());
            }
        }
        Self { by_first, keys }
    }

    fn search(&self, text: &str, start: usize) -> Option<Range<usize>> {
        for (index, letter) in after(text, start).char_indices() {
            let Some(keys) = self.by_first.get(&letter) else {
                continue;
            };
            let place = start + index;
            let rest = after(text, place);
            if let Some(key) = keys.iter().find(|key| rest.starts_with(key.as_str())) {
                return Some(place..place + key.len());
            }
        }
        None
    }
}

/// `process_text` of the plugin.
pub fn process_text(env: &mut Env, state: &mut State<'_>, raw: Raw, is_active: bool) {
    let mut segments = Vec::new();
    if let Some(last) = state.items.pop_if(|item| matches!(item, Item::Text { .. }))
        && let Item::Text { raw, is_active } = last
    {
        segments.push((raw, is_active));
    }
    segments.push((raw, is_active));
    let src = state.src;
    let text: String = segments.iter().map(|(raw, _)| raw.get(src)).collect();
    if env.matcher.is_none() {
        env.add_key(Key::AbbreviationPattern);
    }
    let abbreviations = &env.abbreviations;
    let matcher = env
        .matcher
        .get_or_insert_with(|| Matcher::new(abbreviations));
    let mut pos = 0;
    while let Some(found) = matcher.search(&text, pos) {
        add_segments(state, &segments, pos..found.start);
        pos = found.end;
        let label = part(&text, found);
        let title = abbreviations
            .get(label)
            .map_or_else(|| Arc::new(Shared::new(String::new())), Arc::clone);
        let token = Token::parent(Kind::Abbr, vec![Token::raw(Kind::Text, label)]);
        state.push_parent(token.with(Attrs::Title(title)), 1, None);
    }
    add_segments(state, &segments, pos..text.len());
}

/// `_append_text_segments`.
fn add_segments(state: &mut State<'_>, segments: &[(Raw, bool)], range: Range<usize>) {
    if range.is_empty() {
        return;
    }
    let mut offset = 0;
    for (raw, is_active) in segments {
        let length = raw.get(state.src).len();
        if range.start < offset + length && range.end > offset {
            let part = range.start.saturating_sub(offset)..(range.end - offset).min(length);
            state.items.push(Item::Text {
                raw: raw.slice(state.src, part),
                is_active: *is_active,
            });
        }
        offset += length;
    }
}
