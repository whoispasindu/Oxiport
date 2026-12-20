//! Verb pluralization and present participles.

use crate::engine::{Answer, Count, Declined, Engine, plain};
use crate::recase::partition_word;
use crate::tables::{
    PL_SB_IRREGULAR_S, PL_SB_SINGULAR_S_BYSIZE, PL_SB_SINGULAR_S_COMPLETE,
    PL_SB_UNINFLECTED_S_COMPLETE, PL_SB_UNINFLECTED_S_ENDINGS, PL_V_OES_OE,
    PL_V_OES_OE_ENDINGS_SIZE4, PL_V_OES_OE_ENDINGS_SIZE5, PLVERB_AMBIGUOUS_PRES,
    PLVERB_IRREGULAR_NON_PRES, PLVERB_IRREGULAR_PRES,
};
use crate::word::{Word, apply_endings, ends_any, slice_end, swap};

const PART_ENDINGS: &[(&str, usize, &str)] = &[
    ("ie", 2, "ying"),
    ("ae", 1, "ing"),
    ("ue", 1, "ing"),
    ("ye", 1, "ing"),
    ("ski", 0, "ing"),
];

fn is_plverb_special_s(word: &str) -> bool {
    PL_SB_SINGULAR_S_COMPLETE.contains(word)
        || PL_SB_SINGULAR_S_BYSIZE.ends(word)
        || PL_SB_UNINFLECTED_S_COMPLETE.contains(word)
        || PL_SB_UNINFLECTED_S_ENDINGS.ends(word)
        || PL_SB_IRREGULAR_S.get(word).is_some()
        || ends_any(word, &["cis", "sis", "xis", "ceps"])
        || (word.len() >= 2
            && word.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
            && word.ends_with('s'))
}

impl Engine {
    /// Returns the plural of verb `text`.
    pub fn plural_verb(&self, text: &str, count: Count, zero: bool) -> Answer<String> {
        if !plain(text) {
            return Err(Declined);
        }
        let (pre, word, post) = partition_word(text)?;
        if word.is_empty() {
            return Ok(text.to_string());
        }
        let inflected = match self.pl_special_verb(word, count, zero)? {
            Some(s) if !s.is_empty() => s,
            _ => self.pl_general_verb(word, count),
        };
        Ok(format!("{pre}{}{post}", self.postprocess(word, &inflected)))
    }

    pub(crate) fn pl_special_verb(
        &self,
        word: &str,
        count: Count,
        zero: bool,
    ) -> Answer<Option<String>> {
        if self.modes.zero && zero {
            return Ok(None);
        }
        if self.resolve_count(count) == Count::One {
            return Ok(Some(word.to_string()));
        }
        if let Some(value) = self.ud_match(word, &self.verbs) {
            return Ok(Some(value.to_string()));
        }
        let Some(w) = Word::new(word) else {
            return Ok(None);
        };
        if let Some(pl) = PLVERB_IRREGULAR_PRES.get(w.first()) {
            let rest = word.get(w.first().len()..).unwrap_or("");
            return Ok(Some(format!("{pl}{rest}")));
        }
        if PLVERB_IRREGULAR_NON_PRES.contains(w.first()) {
            return Ok(Some(word.to_string()));
        }
        if let Some(stem) = w.first().strip_suffix("n't") {
            if let Some(pl) = PLVERB_IRREGULAR_PRES.get(stem) {
                let rest = word.get(w.first().len()..).unwrap_or("");
                return Ok(Some(format!("{pl}n't{rest}")));
            }
            return Ok(Some(word.to_string()));
        }
        if is_plverb_special_s(word) || word.contains(' ') {
            return Ok(None);
        }
        if w.lowered == "quizzes" {
            return Ok(Some("quiz".to_string()));
        }
        if ends_any(&w.lowered, &["ches", "shes", "zzes", "sses", "xes"]) {
            return Ok(Some(swap(word, 2, "")));
        }
        if w.lowered.ends_with("ies") && word.len() > 3 {
            return Ok(Some(swap(&w.lowered, 3, "y")));
        }
        if PL_V_OES_OE.contains(&w.lowered)
            || PL_V_OES_OE_ENDINGS_SIZE4.ends(&w.lowered)
            || PL_V_OES_OE_ENDINGS_SIZE5.ends(&w.lowered)
        {
            return Ok(Some(swap(word, 1, "")));
        }
        if w.lowered.ends_with("oes") && word.len() > 3 {
            return Ok(Some(swap(&w.lowered, 2, "")));
        }
        if w.lowered.ends_with('s') && w.lowered.len() >= 2 && slice_end(&w.lowered, 2, 1) != "s" {
            return Ok(Some(swap(word, 1, "")));
        }
        Ok(None)
    }

    fn pl_general_verb(&self, word: &str, count: Count) -> String {
        if self.resolve_count(count) == Count::One {
            return word.to_string();
        }
        let (first, rest) = match word.find(' ') {
            Some(i) => (word.get(..i).unwrap_or(word), word.get(i..).unwrap_or("")),
            None => (word, ""),
        };
        if let Some(pl) = PLVERB_AMBIGUOUS_PRES.get(&first.to_ascii_lowercase()) {
            return format!("{pl}{rest}");
        }
        word.to_string()
    }

    /// Returns the present participle for 3rd-person singular verb `word`.
    pub fn present_participle(&self, word: &str) -> Answer<String> {
        let plv = self.plural_verb(word, Count::Many, false)?;
        if let Some(res) = apply_endings(&plv, &plv, PART_ENDINGS) {
            return Ok(res);
        }
        if let Some(&[prev, b'i']) = plv.as_bytes().last_chunk::<2>()
            && prev != b'b'
        {
            return Ok(swap(&plv, 2, "ing"));
        }
        match plv.as_str() {
            "are" | "were" => return Ok("being".to_string()),
            "had" => return Ok("having".to_string()),
            "hoe" | "be" => return Ok(format!("{plv}ing")),
            _ => {}
        }
        if let Some(stem) = plv.strip_suffix('e')
            && stem.as_bytes().last().is_some_and(|&b| b != b'e')
        {
            return Ok(format!("{stem}ing"));
        }
        if plv.ends_with("er") {
            return Ok(format!("{plv}ing"));
        }
        if ends_any(&plv, &["ac", "ec", "ic", "oc", "uc"]) {
            return Ok(format!("{plv}king"));
        }
        if let Some(&[a, b, c]) = plv.as_bytes().last_chunk::<3>()
            && !b"aeiou".contains(&a)
            && b"aeiouy".contains(&b)
            && b"bdgmnprst".contains(&c)
        {
            return Ok(format!("{plv}{}ing", c as char));
        }
        Ok(format!("{plv}ing"))
    }
}
