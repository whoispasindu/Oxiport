//! Parsed word view and safe ASCII slicing helpers.

use crate::table::Table;

/// Lowercased and whitespace-split view of a word, matching Python's `Words`.
pub struct Word<'a> {
    pub text: &'a str,
    pub lowered: String,
    pub parts: Vec<&'a str>,
}

impl<'a> Word<'a> {
    pub(crate) fn new(text: &'a str) -> Option<Self> {
        let parts: Vec<&'a str> = text.split_ascii_whitespace().collect();
        if parts.is_empty() {
            return None;
        }
        Some(Self {
            text,
            lowered: text.to_ascii_lowercase(),
            parts,
        })
    }

    pub(crate) fn first(&self) -> &'a str {
        self.parts.first().copied().unwrap_or("")
    }

    pub(crate) fn last(&self) -> &'a str {
        self.parts.last().copied().unwrap_or("")
    }
}

pub(crate) fn drop_end(text: &str, n: usize) -> &str {
    text.get(..text.len().saturating_sub(n)).unwrap_or("")
}

pub(crate) fn swap(word: &str, cut: usize, add: &str) -> String {
    format!("{}{add}", drop_end(word, cut))
}

pub(crate) fn ends_any(text: &str, suffixes: &[&str]) -> bool {
    suffixes.iter().any(|&s| text.ends_with(s))
}

pub(crate) fn starts_any(text: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|&p| text.starts_with(p))
}

pub(crate) fn apply_endings(
    word: &str,
    lowered: &str,
    rules: &[(&str, usize, &str)],
) -> Option<String> {
    rules
        .iter()
        .find(|&&(end, _, _)| lowered.ends_with(end))
        .map(|&(_, cut, add)| swap(word, cut, add))
}

pub(crate) fn apply_tables(
    word: &str,
    lowered: &str,
    rules: &[(u8, &Table, usize, &str)],
) -> Option<String> {
    let last = lowered.as_bytes().last().copied()?;
    rules
        .iter()
        .find(|&&(ch, table, _, _)| last == ch && table.ends(lowered))
        .map(|&(_, _, cut, add)| swap(word, cut, add))
}

pub(crate) fn slice_end(text: &str, from_end: usize, to_end: usize) -> &str {
    let start = text.len().saturating_sub(from_end);
    let end = text.len().saturating_sub(to_end);
    if start <= end {
        text.get(start..end).unwrap_or("")
    } else {
        ""
    }
}

pub(crate) fn starts_upper(text: &str) -> bool {
    text.as_bytes()
        .first()
        .is_some_and(|b| !b.is_ascii_lowercase())
}

pub(crate) fn last_two_dash_joined(lowered: &str) -> String {
    let mut parts = lowered.rsplit('-');
    match (parts.next(), parts.next()) {
        (Some(last), Some(prev)) => format!("{prev} {last}"),
        (Some(only), None) => only.to_string(),
        _ => String::new(),
    }
}
