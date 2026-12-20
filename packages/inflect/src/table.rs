//! Static lookup tables and maps for inflection data.

/// Words grouped by byte length, with each group sorted for binary search.
pub struct Table(pub &'static [(usize, &'static [&'static str])]);

impl Table {
    /// Returns true if `word` is an exact entry in the table.
    pub fn contains(&self, word: &str) -> bool {
        self.0
            .binary_search_by_key(&word.len(), |&(len, _)| len)
            .ok()
            .and_then(|i| self.0.get(i))
            .is_some_and(|&(_, words)| words.binary_search(&word).is_ok())
    }

    /// Returns true if `text` ends with any entry in the table.
    pub fn ends(&self, text: &str) -> bool {
        self.0.iter().any(|&(len, words)| {
            text.len()
                .checked_sub(len)
                .and_then(|start| text.get(start..))
                .is_some_and(|tail| words.binary_search(&tail).is_ok())
        })
    }
}

/// Static key-value map sorted by key for binary search.
pub struct Map(pub &'static [(&'static str, &'static str)]);

impl Map {
    /// Looks up `key` in the map.
    pub fn get(&self, key: &str) -> Option<&'static str> {
        let i = self.0.binary_search_by_key(&key, |&(k, _)| k).ok()?;
        self.0.get(i).map(|&(_, value)| value)
    }
}
