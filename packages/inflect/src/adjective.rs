//! Adjective pluralization.

use crate::engine::{Answer, Count, Declined, Engine, plain};
use crate::recase::partition_word;
use crate::tables::{PL_ADJ_POSS, PL_ADJ_SPECIAL};

impl Engine {
    /// Returns the plural of adjective `text`.
    pub fn plural_adj(&self, text: &str, count: Count) -> Answer<String> {
        if !plain(text) {
            return Err(Declined);
        }
        let (pre, word, post) = partition_word(text)?;
        if word.is_empty() {
            return Ok(text.to_string());
        }
        let inflected = match self.pl_special_adjective(word, count)? {
            Some(s) if !s.is_empty() => s,
            _ => word.to_string(),
        };
        Ok(format!("{pre}{}{post}", self.postprocess(word, &inflected)))
    }

    pub(crate) fn pl_special_adjective(&self, word: &str, count: Count) -> Answer<Option<String>> {
        if self.resolve_count(count) == Count::One {
            return Ok(Some(word.to_string()));
        }

        if let Some(value) = self.ud_match(word, &self.adjectives) {
            return Ok(Some(value.to_string()));
        }

        let lowered = word.to_ascii_lowercase();
        if let Some(pl) = PL_ADJ_SPECIAL.get(&lowered) {
            return Ok(Some(pl.to_string()));
        }

        if let Some(pl) = PL_ADJ_POSS.get(&lowered) {
            return Ok(Some(pl.to_string()));
        }

        if let Some(stem) = word
            .strip_suffix("'s")
            .filter(|s| !s.is_empty())
            .or_else(|| word.strip_suffix('\'').filter(|s| !s.is_empty()))
        {
            let pl = self.plural_noun(stem, self.default)?;
            let last = pl.as_bytes().last().ok_or(Declined)?;
            let trailing = if *last == b's' { "" } else { "s" };
            return Ok(Some(format!("{pl}'{trailing}")));
        }

        Ok(None)
    }
}
