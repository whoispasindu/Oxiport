//! General and noun pluralization.

use crate::compound::{
    find_denominator, handle_prepositional_phrase, split_postfix_adj, split_prep_pron,
};
use crate::engine::{Answer, Count, Declined, Engine, plain};
use crate::recase::partition_word;
use crate::table::Table;
use crate::tables::{
    PL_PRON_ACC, PL_PRON_NOM, PL_SB_C_A_AE_BYSIZE, PL_SB_C_A_ATA_BYSIZE, PL_SB_C_EN_INA_BYSIZE,
    PL_SB_C_EX_ICES_BYSIZE, PL_SB_C_I_BYSIZE, PL_SB_C_IM_BYSIZE, PL_SB_C_IS_IDES_BYSIZE,
    PL_SB_C_IX_ICES_BYSIZE, PL_SB_C_O_I_BYSIZE, PL_SB_C_ON_A_BYSIZE, PL_SB_C_UM_A_BYSIZE,
    PL_SB_C_US_I_BYSIZE, PL_SB_C_US_US_BYSIZE, PL_SB_IRREGULAR, PL_SB_IRREGULAR_CAPS,
    PL_SB_IRREGULAR_COMPOUND, PL_SB_SINGULAR_S_BYSIZE, PL_SB_SINGULAR_S_COMPLETE,
    PL_SB_U_A_AE_BYSIZE, PL_SB_U_CH_CHS_BYSIZE, PL_SB_U_EX_ICES_BYSIZE, PL_SB_U_IX_ICES_BYSIZE,
    PL_SB_U_LOUSE_LICE_BYSIZE, PL_SB_U_MAN_MANS_BYSIZE, PL_SB_U_MAN_MANS_CAPS_BYSIZE,
    PL_SB_U_O_OS_BYSIZE, PL_SB_U_O_OS_COMPLETE, PL_SB_U_ON_A_BYSIZE, PL_SB_U_UM_A_BYSIZE,
    PL_SB_U_US_I_BYSIZE, PL_SB_UNINFLECTED_BYSIZE, PL_SB_UNINFLECTED_CAPS,
    PL_SB_UNINFLECTED_COMPLETE, PL_SB_UNINFLECTED_HERD, PL_SB_Z_ZES_BYSIZE, PL_SB_ZE_ZES_BYSIZE,
};
use crate::word::{
    Word, apply_endings, apply_tables, ends_any, last_two_dash_joined, slice_end, starts_upper,
    swap,
};

const PL_FAMILIES: &[(&str, usize, &str)] = &[
    ("quy", 1, "ies"),
    ("mouse", 5, "mice"),
    ("goose", 5, "geese"),
    ("tooth", 5, "teeth"),
    ("foot", 4, "feet"),
    ("taco", 5, "tacos"),
    ("ceps", 0, ""),
    ("zoon", 2, "a"),
    ("cis", 2, "es"),
    ("sis", 2, "es"),
    ("xis", 2, "es"),
];

static UNASSIMILATED: &[(u8, &Table, usize, &str)] = &[
    (b'h', &PL_SB_U_CH_CHS_BYSIZE, 0, "s"),
    (b'x', &PL_SB_U_EX_ICES_BYSIZE, 2, "ices"),
    (b'x', &PL_SB_U_IX_ICES_BYSIZE, 2, "ices"),
    (b'm', &PL_SB_U_UM_A_BYSIZE, 2, "a"),
    (b's', &PL_SB_U_US_I_BYSIZE, 2, "i"),
    (b'n', &PL_SB_U_ON_A_BYSIZE, 2, "a"),
    (b'a', &PL_SB_U_A_AE_BYSIZE, 0, "e"),
];

static CLASSICAL_ANCIENT: &[(u8, &Table, usize, &str)] = &[
    (b'n', &PL_SB_C_EN_INA_BYSIZE, 2, "ina"),
    (b'x', &PL_SB_C_EX_ICES_BYSIZE, 2, "ices"),
    (b'x', &PL_SB_C_IX_ICES_BYSIZE, 2, "ices"),
    (b'm', &PL_SB_C_UM_A_BYSIZE, 2, "a"),
    (b's', &PL_SB_C_US_I_BYSIZE, 2, "i"),
    (b's', &PL_SB_C_US_US_BYSIZE, 0, ""),
    (b'a', &PL_SB_C_A_AE_BYSIZE, 0, "e"),
    (b'a', &PL_SB_C_A_ATA_BYSIZE, 0, "ta"),
    (b's', &PL_SB_C_IS_IDES_BYSIZE, 1, "des"),
    (b'o', &PL_SB_C_O_I_BYSIZE, 1, "i"),
    (b'n', &PL_SB_C_ON_A_BYSIZE, 2, "a"),
];

fn pl_pronouns(w: &Word<'_>) -> Option<String> {
    if let Some((prefix, pron)) = split_prep_pron(w)
        && let Some(pl) = PL_PRON_ACC.get(pron)
    {
        return Some(format!("{prefix}{pl}"));
    }
    PL_PRON_NOM
        .get(&w.lowered)
        .or_else(|| PL_PRON_ACC.get(&w.lowered))
        .map(str::to_string)
}

fn pl_irregular(w: &Word<'_>, last: &str) -> Option<String> {
    if let Some(pl) = PL_SB_IRREGULAR_CAPS.get(w.last()) {
        return Some(swap(w.text, w.last().len(), pl));
    }
    if let Some(pl) = PL_SB_IRREGULAR.get(last) {
        return Some(swap(w.text, last.len(), pl));
    }
    let dash_joined = last_two_dash_joined(&w.lowered);
    PL_SB_IRREGULAR_COMPOUND
        .get(&dash_joined)
        .map(|pl| swap(w.text, dash_joined.len(), pl))
}

fn pl_sibilants(w: &Word<'_>, last: &str) -> Option<String> {
    if PL_SB_SINGULAR_S_COMPLETE.contains(last)
        || PL_SB_SINGULAR_S_BYSIZE.ends(&w.lowered)
        || (w.lowered.ends_with("es") && starts_upper(w.text))
    {
        return Some(swap(w.text, 0, "es"));
    }
    if w.lowered.ends_with('z') {
        if PL_SB_Z_ZES_BYSIZE.ends(&w.lowered) {
            return Some(swap(w.text, 0, "es"));
        }
        if slice_end(&w.lowered, 2, 1) != "z" {
            return Some(swap(w.text, 0, "zes"));
        }
    }
    if w.lowered.ends_with("ze") && PL_SB_ZE_ZES_BYSIZE.ends(&w.lowered) {
        return Some(swap(w.text, 0, "s"));
    }
    ends_any(&w.lowered, &["ch", "sh", "zz", "ss", "x"]).then(|| swap(w.text, 0, "es"))
}

fn pl_f_to_ves(w: &Word<'_>) -> Option<String> {
    if ends_any(&w.lowered, &["elf", "alf", "olf", "arf"])
        || (w.lowered.ends_with("eaf") && slice_end(&w.lowered, 4, 3) != "d")
    {
        return Some(swap(w.text, 1, "ves"));
    }
    ends_any(&w.lowered, &["nife", "life", "wife"]).then(|| swap(w.text, 2, "ves"))
}

fn pl_o_to_os(w: &Word<'_>, last: &str) -> Option<String> {
    if PL_SB_U_O_OS_COMPLETE.contains(last)
        || PL_SB_U_O_OS_BYSIZE.ends(&w.lowered)
        || ends_any(&w.lowered, &["ao", "eo", "io", "oo", "uo"])
    {
        return Some(swap(w.text, 0, "s"));
    }
    w.lowered.ends_with('o').then(|| swap(w.text, 0, "es"))
}

impl Engine {
    /// Returns the plural of `text` (trying adjective, verb, then noun).
    pub fn plural(&self, text: &str, count: Count, zero: bool) -> Answer<String> {
        if !plain(text) {
            return Err(Declined);
        }
        let (pre, word, post) = partition_word(text)?;
        if word.is_empty() {
            return Ok(text.to_string());
        }
        let inflected = match self.pl_special_adjective(word, count)? {
            Some(s) if !s.is_empty() => s,
            _ => match self.pl_special_verb(word, count, zero)? {
                Some(s) if !s.is_empty() => s,
                _ => self.plnoun(word, count)?,
            },
        };
        Ok(format!("{pre}{}{post}", self.postprocess(word, &inflected)))
    }

    /// Returns the plural of noun `text`.
    pub fn plural_noun(&self, text: &str, count: Count) -> Answer<String> {
        if !plain(text) {
            return Err(Declined);
        }
        let (pre, word, post) = partition_word(text)?;
        if word.is_empty() {
            return Ok(text.to_string());
        }
        let inflected = self.plnoun(word, count)?;
        Ok(format!("{pre}{}{post}", self.postprocess(word, &inflected)))
    }

    pub(crate) fn plnoun(&self, word: &str, count: Count) -> Answer<String> {
        if self.resolve_count(count) == Count::One {
            return Ok(word.to_string());
        }
        if let Some(value) = self.ud_match(word, &self.nouns) {
            return Ok(value.to_string());
        }
        if word.is_empty() {
            return Ok(String::new());
        }
        let Some(w) = Word::new(word) else {
            return Err(Declined);
        };
        let last = w.last().to_ascii_lowercase();
        if let Some(res) = self.pl_uninflected(&w, &last)? {
            return Ok(res);
        }
        if let Some(res) = self.pl_compounds(&w)? {
            return Ok(res);
        }
        Ok(pl_pronouns(&w)
            .or_else(|| pl_irregular(&w, &last))
            .or_else(|| self.pl_families(&w))
            .or_else(|| self.pl_assimilated(&w))
            .or_else(|| pl_sibilants(&w, &last))
            .or_else(|| pl_f_to_ves(&w))
            .or_else(|| self.pl_y_to_ies(&w))
            .or_else(|| pl_o_to_os(&w, &last))
            .unwrap_or_else(|| swap(word, 0, "s")))
    }

    fn pl_uninflected(&self, w: &Word<'_>, last: &str) -> Answer<Option<String>> {
        if PL_SB_UNINFLECTED_COMPLETE.contains(last) {
            if w.parts.len() >= 3
                && let Some(handled) = self.handle_long_compounds(w, Count::Many)?
                && !handled.is_empty()
            {
                return Ok(Some(handled));
            }
            return Ok(Some(w.text.to_string()));
        }
        if PL_SB_UNINFLECTED_CAPS.contains(w.text)
            || PL_SB_UNINFLECTED_BYSIZE.ends(&w.lowered)
            || (self.modes.herd && PL_SB_UNINFLECTED_HERD.contains(last))
        {
            return Ok(Some(w.text.to_string()));
        }
        Ok(None)
    }

    fn pl_compounds(&self, w: &Word<'_>) -> Answer<Option<String>> {
        if let Some((head, rest)) = split_postfix_adj(w.text, &w.lowered) {
            return Ok(Some(format!("{}{rest}", self.plnoun(head, Count::Many)?)));
        }
        if w.lowered.contains(" a ") || w.lowered.contains("-a-") {
            return Err(Declined);
        }
        if w.parts.len() >= 3
            && let Some(handled) = self.handle_long_compounds(w, Count::Many)?
        {
            return Ok(Some(handled));
        }
        if let Some(index) = find_denominator(&w.lowered) {
            let (head, rest) = w.text.split_at_checked(index).ok_or(Declined)?;
            return Ok(Some(format!("{}{rest}", self.plnoun(head, self.default)?)));
        }
        if w.parts.len() >= 2 && w.parts.get(w.parts.len() - 2) == Some(&"degree") {
            let mut out = self.plnoun(w.first(), self.default)?;
            for part in w.parts.iter().skip(1) {
                out.push(' ');
                out.push_str(part);
            }
            return Ok(Some(out));
        }
        handle_prepositional_phrase(&w.lowered, '-', |head| {
            Ok(Some(self.plnoun(head, Count::Many)?))
        })
    }

    fn pl_families(&self, w: &Word<'_>) -> Option<String> {
        if w.lowered.ends_with("person") {
            return Some(if self.modes.persons {
                swap(w.text, 0, "s")
            } else {
                swap(w.text, 4, "ople")
            });
        }
        if w.lowered.ends_with("man") {
            return Some(
                if PL_SB_U_MAN_MANS_BYSIZE.ends(&w.lowered)
                    || PL_SB_U_MAN_MANS_CAPS_BYSIZE.ends(w.text)
                {
                    swap(w.text, 0, "s")
                } else {
                    swap(w.text, 3, "men")
                },
            );
        }
        if w.lowered.ends_with("louse") {
            return Some(if PL_SB_U_LOUSE_LICE_BYSIZE.contains(&w.lowered) {
                swap(w.text, 5, "lice")
            } else {
                swap(w.text, 0, "s")
            });
        }
        if w.lowered == "die" {
            return Some("dice".to_string());
        }
        apply_endings(w.text, &w.lowered, PL_FAMILIES)
    }

    fn pl_assimilated(&self, w: &Word<'_>) -> Option<String> {
        if let Some(res) = apply_tables(w.text, &w.lowered, UNASSIMILATED) {
            return Some(res);
        }
        if !self.modes.ancient {
            return None;
        }
        if w.lowered.ends_with("trix") {
            return Some(swap(w.text, 1, "ces"));
        }
        if ends_any(&w.lowered, &["eau", "ieu"]) {
            return Some(swap(w.text, 0, "x"));
        }
        if w.text.len() > 4 && ends_any(&w.lowered, &["ynx", "inx", "anx"]) {
            return Some(swap(w.text, 1, "ges"));
        }
        if let Some(res) = apply_tables(w.text, &w.lowered, CLASSICAL_ANCIENT) {
            return Some(res);
        }
        if PL_SB_C_I_BYSIZE.ends(&w.lowered) {
            return Some(swap(w.text, 0, "i"));
        }
        PL_SB_C_IM_BYSIZE
            .ends(&w.lowered)
            .then(|| swap(w.text, 0, "im"))
    }

    fn pl_y_to_ies(&self, w: &Word<'_>) -> Option<String> {
        if !w.lowered.ends_with('y') {
            return None;
        }
        if "aeiou".contains(slice_end(&w.lowered, 2, 1))
            || w.text.len() == 1
            || (self.modes.names && starts_upper(w.last()))
        {
            return Some(swap(w.text, 0, "s"));
        }
        Some(swap(w.text, 1, "ies"))
    }
}
