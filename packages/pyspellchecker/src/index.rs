//! Read-only index of the dictionary words, probed by edit hash.

use crate::edits::{Alphabet, Edit, Editor, hash_word};

const MIX: u64 = 0xD6E8_FEB8_6659_FD93;
const FILTER_BITS_PER_WORD: usize = 32;

/// Hash index over a set of words with a bit filter in front of it.
pub struct WordIndex {
    chars: Vec<char>,
    ends: Vec<usize>,
    entries: Vec<(u64, u32)>,
    buckets: Vec<u32>,
    bucket_shift: u32,
    filter: Vec<u64>,
    filter_shift: u32,
}

impl WordIndex {
    /// Builds the index, or returns `None` when there are more words than it can address.
    pub fn build<S: AsRef<str>>(words: impl IntoIterator<Item = S>) -> Option<Self> {
        let mut chars = Vec::new();
        let mut ends = Vec::new();
        let mut entries = Vec::new();
        for word in words {
            let start = chars.len();
            chars.extend(word.as_ref().chars());
            let id = u32::try_from(ends.len()).ok()?;
            entries.push((hash_word(&chars[start..]).wrapping_mul(MIX), id));
            ends.push(chars.len());
        }
        u32::try_from(entries.len()).ok()?;
        entries.sort_unstable();

        let bucket_bits = entries.len().max(2).next_power_of_two().trailing_zeros();
        let filter_bits = (entries.len().max(2) * FILTER_BITS_PER_WORD)
            .next_power_of_two()
            .trailing_zeros();
        let bucket_shift = 64 - bucket_bits;
        let filter_shift = 64 - filter_bits;
        let mut buckets = vec![0u32; (1 << bucket_bits) + 1];
        let mut filter = vec![0u64; 1 << (filter_bits - 6)];
        for &(key, _) in &entries {
            buckets[(key >> bucket_shift) as usize + 1] += 1;
            let bit = key >> filter_shift;
            filter[(bit >> 6) as usize] |= 1 << (bit & 63);
        }
        for i in 1..buckets.len() {
            buckets[i] += buckets[i - 1];
        }
        Some(Self {
            chars,
            ends,
            entries,
            buckets,
            bucket_shift,
            filter,
            filter_shift,
        })
    }

    /// Returns the word with the given id.
    pub fn word(&self, id: u32) -> &[char] {
        let id = id as usize;
        let start = if id == 0 { 0 } else { self.ends[id - 1] };
        &self.chars[start..self.ends[id]]
    }

    fn find(&self, hash: u64, matches: impl Fn(&[char]) -> bool) -> Option<u32> {
        let key = hash.wrapping_mul(MIX);
        let bit = key >> self.filter_shift;
        if self.filter[(bit >> 6) as usize] & (1 << (bit & 63)) == 0 {
            return None;
        }
        let bucket = (key >> self.bucket_shift) as usize;
        let range = self.buckets[bucket] as usize..self.buckets[bucket + 1] as usize;
        self.entries[range]
            .iter()
            .filter(|&&(entry, _)| entry == key)
            .map(|&(_, id)| id)
            .find(|&id| matches(self.word(id)))
    }

    /// Adds to `found` the ids of all words one edit away from `word`.
    pub fn collect_neighbours(
        &self,
        editor: &mut Editor,
        word: &[char],
        alphabet: &Alphabet,
        found: &mut Vec<u32>,
    ) {
        editor.visit(word, alphabet, |hash, edit: Edit| {
            if let Some(id) = self.find(hash, |target| edit.apply(word) == target) {
                found.push(id);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn chars(word: &str) -> Vec<char> {
        word.chars().collect()
    }

    #[test]
    fn neighbours_match_a_linear_scan() {
        let words = [
            "", "a", "ab", "abc", "acb", "bc", "émoi", "emoi", "abcd", "zzz",
        ];
        let index = WordIndex::build(words).unwrap();
        let alphabet = Alphabet::new("abcdemoiz".chars().chain(['é']));
        let mut editor = Editor::default();
        for query in ["", "a", "abc", "emoi", "emo", "zz", "abdc", "qqqqqq"] {
            let query = chars(query);
            let edits: BTreeSet<_> = editor.edits(&query, &alphabet).into_iter().collect();
            let expected: BTreeSet<_> = words
                .iter()
                .map(|word| chars(word))
                .filter(|word| edits.contains(word))
                .collect();
            let mut found = Vec::new();
            index.collect_neighbours(&mut editor, &query, &alphabet, &mut found);
            let found: BTreeSet<_> = found.iter().map(|&id| index.word(id).to_vec()).collect();
            assert_eq!(found, expected, "{query:?}");
        }
    }

    #[test]
    fn empty_index_finds_nothing() {
        let index = WordIndex::build(Vec::<&str>::new()).unwrap();
        let mut found = Vec::new();
        let alphabet = Alphabet::new(['a']);
        index.collect_neighbours(&mut Editor::default(), &['a'], &alphabet, &mut found);
        assert!(found.is_empty());
    }
}
