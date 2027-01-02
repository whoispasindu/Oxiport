//! Compact n-gram trie and reusable matcher for BLEU and chrF.

use std::collections::HashMap;

/// Token identifier used when a hypothesis token never appears in the references.
pub const MISSING: u32 = u32::MAX;

/// Maps words of one segment to dense integer identifiers.
#[derive(Debug, Default, Clone)]
pub struct Vocab {
    ids: HashMap<String, u32>,
}

impl Vocab {
    /// Returns the identifier for `word`, assigning a new one if absent.
    pub fn intern(&mut self, word: &str) -> Option<u32> {
        if let Some(&id) = self.ids.get(word) {
            return Some(id);
        }
        let next = u32::try_from(self.ids.len()).ok()?;
        if next == MISSING {
            return None;
        }
        self.ids.insert(word.to_owned(), next);
        Some(next)
    }

    /// Looks up `word`, returning `MISSING` when it is absent.
    pub fn lookup(&self, word: &str) -> u32 {
        self.ids.get(word).copied().unwrap_or(MISSING)
    }
}

/// Reference n-gram counts stored in a trie keyed by `(parent, token)`.
#[derive(Debug, Clone)]
pub struct Trie {
    max_order: usize,
    children: HashMap<(u32, u32), u32>,
    counts: Vec<u32>,
}

impl Trie {
    /// Creates an empty trie for n-grams up to `max_order`.
    pub fn new(max_order: usize) -> Self {
        Self {
            max_order,
            children: HashMap::new(),
            counts: vec![0],
        }
    }

    /// Adds all n-grams of one reference, incrementing counts.
    pub fn add_single(&mut self, tokens: &[u32]) {
        if self.max_order == 0 {
            return;
        }
        for start in 0..tokens.len() {
            let mut node = 0u32;
            for offset in 0..self.max_order {
                let Some(&tok) = tokens.get(start + offset) else {
                    break;
                };
                let Some(next) = self.child_or_insert(node, tok) else {
                    return;
                };
                if let Some(slot) = self.counts.get_mut(next as usize) {
                    *slot = slot.saturating_add(1);
                }
                node = next;
            }
        }
    }

    /// Merges one reference into the trie by taking the per-n-gram maximum.
    pub fn add_max(&mut self, tokens: &[u32], local: &mut Vec<u32>, touched: &mut Vec<u32>) {
        if self.max_order == 0 {
            return;
        }
        for start in 0..tokens.len() {
            let mut node = 0u32;
            for offset in 0..self.max_order {
                let Some(&tok) = tokens.get(start + offset) else {
                    break;
                };
                let Some(next) = self.child_or_insert(node, tok) else {
                    break;
                };
                let idx = next as usize;
                if local.len() <= idx {
                    local.resize(idx + 1, 0);
                }
                if let Some(slot) = local.get_mut(idx) {
                    if *slot == 0 {
                        touched.push(next);
                    }
                    *slot = slot.saturating_add(1);
                }
                node = next;
            }
        }
        for &node in touched.iter() {
            let idx = node as usize;
            if let (Some(dest), Some(cur)) = (self.counts.get_mut(idx), local.get_mut(idx)) {
                if *cur > *dest {
                    *dest = *cur;
                }
                *cur = 0;
            }
        }
        touched.clear();
    }

    fn child_or_insert(&mut self, parent: u32, tok: u32) -> Option<u32> {
        if let Some(&id) = self.children.get(&(parent, tok)) {
            return Some(id);
        }
        let next = u32::try_from(self.counts.len()).ok()?;
        self.counts.push(0);
        self.children.insert((parent, tok), next);
        Some(next)
    }

    /// Counts clipped matches for each order `1..=max_order` into `matches`.
    pub fn count_matches(&self, tokens: &[u32], matcher: &mut Matcher, matches: &mut [usize]) {
        if self.max_order == 0 || self.counts.len() <= 1 {
            return;
        }
        matcher.reset(self.counts.len());
        for start in 0..tokens.len() {
            let mut node = 0u32;
            for (offset, dest) in matches.iter_mut().enumerate().take(self.max_order) {
                let Some(&tok) = tokens.get(start + offset) else {
                    break;
                };
                if tok == MISSING {
                    break;
                }
                let Some(&next) = self.children.get(&(node, tok)) else {
                    break;
                };
                node = next;
                let limit = self.counts.get(node as usize).copied().unwrap_or(0);
                if matcher.take(node as usize, limit) {
                    *dest += 1;
                }
            }
        }
    }
}

/// Scratch state reused across segments to clip hypothesis n-gram counts.
#[derive(Debug, Default)]
pub struct Matcher {
    epoch: u32,
    stamp: Vec<u32>,
    seen: Vec<u32>,
}

impl Matcher {
    fn reset(&mut self, size: usize) {
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.stamp.fill(0);
            self.epoch = 1;
        }
        if self.stamp.len() < size {
            self.stamp.resize(size, 0);
            self.seen.resize(size, 0);
        }
    }

    fn take(&mut self, idx: usize, limit: u32) -> bool {
        let Some(mark) = self.stamp.get_mut(idx) else {
            return false;
        };
        let Some(count) = self.seen.get_mut(idx) else {
            return false;
        };
        if *mark != self.epoch {
            *mark = self.epoch;
            *count = 0;
        }
        if *count < limit {
            *count += 1;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_max_counts_and_clips_matches() {
        let mut trie = Trie::new(2);
        let mut local = Vec::new();
        let mut touched = Vec::new();
        trie.add_max(&[1, 1, 2], &mut local, &mut touched);
        trie.add_max(&[1, 2, 2], &mut local, &mut touched);
        let mut matcher = Matcher::default();
        let mut out = [0usize; 2];
        trie.count_matches(&[1, 1, 1, 2, 2], &mut matcher, &mut out);
        assert_eq!(out, [4, 3]);
    }
}
