//! Named entity table and numeric replacement table loaded from `constants`.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

/// Sorted HTML named character references and numeric replacement overrides.
#[derive(Debug)]
pub struct Entities {
    entries: Vec<(String, String)>,
    replacements: Vec<(u64, String)>,
}

impl Entities {
    /// Loads `constants.entities` and `constants.replacementCharacters`.
    pub fn load(constants: &Bound<'_, PyModule>) -> PyResult<Self> {
        let py = constants.py();
        let raw_entities = constants.getattr(pyo3::intern!(py, "entities"))?;
        let entities_dict = raw_entities.cast::<PyDict>()?;
        let mut entries = Vec::with_capacity(entities_dict.len());
        for (key, value) in entities_dict.iter() {
            let name = key.cast::<PyString>()?.to_cow()?.into_owned();
            let text = value.cast::<PyString>()?.to_cow()?.into_owned();
            entries.push((name, text));
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));

        let raw_repl = constants.getattr(pyo3::intern!(py, "replacementCharacters"))?;
        let repl_dict = raw_repl.cast::<PyDict>()?;
        let mut replacements = Vec::with_capacity(repl_dict.len());
        for (key, value) in repl_dict.iter() {
            let code: u64 = key.extract()?;
            let text = value.cast::<PyString>()?.to_cow()?.into_owned();
            replacements.push((code, text));
        }
        replacements.sort_by_key(|(code, _)| *code);

        Ok(Self {
            entries,
            replacements,
        })
    }

    /// Returns whether any entity name starts with `prefix`.
    pub(crate) fn has_keys_with_prefix(&self, prefix: &str) -> bool {
        let idx = self.entries.partition_point(|(k, _)| k.as_str() < prefix);
        self.entries
            .get(idx)
            .is_some_and(|(k, _)| k.starts_with(prefix))
    }

    /// Returns the longest entity `(name, value)` that is a prefix of `text`.
    pub(crate) fn longest_prefix(&self, text: &str) -> Option<(&str, &str)> {
        if let Some(found) = self.get(text) {
            return Some(found);
        }
        for (idx, _) in text.char_indices().rev() {
            if let Some(prefix) = text.get(..idx)
                && let Some(found) = self.get(prefix)
            {
                return Some(found);
            }
        }
        None
    }

    /// Looks up a numeric character reference replacement in `replacementCharacters`.
    pub(crate) fn replacement(&self, code: u64) -> Option<&str> {
        self.replacements
            .binary_search_by_key(&code, |(k, _)| *k)
            .ok()
            .and_then(|idx| self.replacements.get(idx))
            .map(|(_, val)| val.as_str())
    }

    fn get(&self, key: &str) -> Option<(&str, &str)> {
        self.entries
            .binary_search_by(|(k, _)| k.as_str().cmp(key))
            .ok()
            .and_then(|idx| self.entries.get(idx))
            .map(|(k, v)| (k.as_str(), v.as_str()))
    }

    #[cfg(test)]
    pub(crate) fn from_pairs(entries: &[(&str, &str)], replacements: &[(u64, &str)]) -> Self {
        let mut entries: Vec<(String, String)> = entries
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let mut replacements: Vec<(u64, String)> = replacements
            .iter()
            .map(|(k, v)| (*k, (*v).to_owned()))
            .collect();
        replacements.sort_by_key(|(k, _)| *k);
        Self {
            entries,
            replacements,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Entities;

    #[test]
    fn prefix_and_longest_match() {
        let entities = Entities::from_pairs(
            &[
                ("amp", "&"),
                ("amp;", "&"),
                ("not", "\u{00AC}"),
                ("notin;", "\u{2209}"),
            ],
            &[(0, "\u{FFFD}"), (0x80, "\u{20AC}")],
        );
        assert!(entities.has_keys_with_prefix("not"));
        assert!(entities.has_keys_with_prefix("noti"));
        assert!(!entities.has_keys_with_prefix("notit"));
        assert_eq!(entities.longest_prefix("noti"), Some(("not", "\u{00AC}")));
        assert_eq!(
            entities.longest_prefix("notin;"),
            Some(("notin;", "\u{2209}"))
        );
        assert_eq!(entities.longest_prefix("xyz"), None);
        assert_eq!(entities.replacement(0), Some("\u{FFFD}"));
        assert_eq!(entities.replacement(0x80), Some("\u{20AC}"));
        assert_eq!(entities.replacement(0x41), None);
    }
}
