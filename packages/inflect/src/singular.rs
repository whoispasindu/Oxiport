//! Noun singularization.

use crate::compound::{handle_prepositional_phrase, split_postfix_adj, split_prep_pron};
use crate::engine::{Answer, Count, Declined, Engine, plain};
use crate::recase::partition_word;
use crate::table::Table;
use crate::tables::{
    PL_SB_C_US_US_BYSIZE, PL_SB_UNINFLECTED_BYSIZE, PL_SB_UNINFLECTED_CAPS,
    PL_SB_UNINFLECTED_COMPLETE, PL_SB_UNINFLECTED_HERD, SI_PRON, SI_SB_C_A_AE_BYSIZE,
    SI_SB_C_A_ATA_BYSIZE, SI_SB_C_EN_INA_BYSIZE, SI_SB_C_EX_ICES_BYSIZE, SI_SB_C_I_BYSIZE,
    SI_SB_C_IM_BYSIZE, SI_SB_C_IS_IDES_BYSIZE, SI_SB_C_IX_ICES_BYSIZE, SI_SB_C_O_I_BYSIZE,
    SI_SB_C_ON_A_BYSIZE, SI_SB_C_UM_A_BYSIZE, SI_SB_C_US_I_BYSIZE, SI_SB_CHES_CHE,
    SI_SB_CHES_CHE_CASE, SI_SB_ES_IS, SI_SB_IES_IE, SI_SB_IES_IE_CASE, SI_SB_IRREGULAR,
    SI_SB_IRREGULAR_CAPS, SI_SB_IRREGULAR_COMPOUND, SI_SB_OES_OE, SI_SB_OES_OE_CASE,
    SI_SB_OIS_OI_CASE, SI_SB_SINGULAR_S_BYSIZE, SI_SB_SINGULAR_S_COMPLETE, SI_SB_SSES_SSE,
    SI_SB_SSES_SSE_CASE, SI_SB_U_A_AE_BYSIZE, SI_SB_U_CH_CHS_BYSIZE, SI_SB_U_EX_ICES_BYSIZE,
    SI_SB_U_IX_ICES_BYSIZE, SI_SB_U_LOUSE_LICE_BYSIZE, SI_SB_U_MAN_MANS_BYSIZE,
    SI_SB_U_MAN_MANS_CAPS_BYSIZE, SI_SB_U_O_OS_BYSIZE, SI_SB_U_O_OS_COMPLETE, SI_SB_U_ON_A_BYSIZE,
    SI_SB_U_UM_A_BYSIZE, SI_SB_U_US_I_BYSIZE, SI_SB_USES_USE, SI_SB_USES_USE_CASE, SI_SB_VES_VE,
    SI_SB_VES_VE_CASE, SI_SB_XES_XE, SI_SB_Z_ZES, SI_SB_ZZES_ZZ, SINGULAR_PRONOUN_GENDERS,
};
use crate::word::{
    Word, apply_endings, apply_tables, ends_any, last_two_dash_joined, slice_end, starts_upper,
    swap,
};

const SI_FAMILIES: &[(&str, usize, &str)] = &[
    ("quies", 3, "y"),
    ("persons", 1, ""),
    ("people", 4, "rson"),
    ("men", 3, "man"),
    ("mice", 4, "mouse"),
    ("geese", 5, "goose"),
    ("teeth", 5, "tooth"),
    ("feet", 4, "foot"),
    ("ceps", 0, ""),
    ("zoa", 1, "on"),
];

static UNASSIMILATED: &[(u8, &Table, usize, &str)] = &[
    (b's', &SI_SB_U_CH_CHS_BYSIZE, 1, ""),
    (b's', &SI_SB_U_EX_ICES_BYSIZE, 4, "ex"),
    (b's', &SI_SB_U_IX_ICES_BYSIZE, 4, "ix"),
    (b'a', &SI_SB_U_UM_A_BYSIZE, 1, "um"),
    (b'i', &SI_SB_U_US_I_BYSIZE, 1, "us"),
    (b'a', &SI_SB_U_ON_A_BYSIZE, 1, "on"),
    (b'e', &SI_SB_U_A_AE_BYSIZE, 1, ""),
];

static CLASSICAL_ANCIENT: &[(u8, &Table, usize, &str)] = &[
    (b'a', &SI_SB_C_EN_INA_BYSIZE, 3, "en"),
    (b's', &SI_SB_C_EX_ICES_BYSIZE, 4, "ex"),
    (b's', &SI_SB_C_IX_ICES_BYSIZE, 4, "ix"),
    (b'a', &SI_SB_C_UM_A_BYSIZE, 1, "um"),
    (b'i', &SI_SB_C_US_I_BYSIZE, 1, "us"),
    (b's', &PL_SB_C_US_US_BYSIZE, 0, ""),
    (b'e', &SI_SB_C_A_AE_BYSIZE, 1, ""),
    (b'a', &SI_SB_C_A_ATA_BYSIZE, 2, ""),
    (b's', &SI_SB_C_IS_IDES_BYSIZE, 3, "s"),
    (b'i', &SI_SB_C_O_I_BYSIZE, 1, "o"),
    (b'a', &SI_SB_C_ON_A_BYSIZE, 1, "on"),
    (b'm', &SI_SB_C_IM_BYSIZE, 2, ""),
    (b'i', &SI_SB_C_I_BYSIZE, 1, ""),
];

static SI_DROP1_CASE: &[&Table] = &[
    &SI_SB_USES_USE_CASE,
    &SI_SB_IES_IE_CASE,
    &SI_SB_OES_OE_CASE,
    &SI_SB_SSES_SSE_CASE,
];

static SI_DROP1_LOWER: &[&Table] = &[
    &SI_SB_USES_USE,
    &SI_SB_IES_IE,
    &SI_SB_OES_OE,
    &SI_SB_SSES_SSE,
];

fn get_si_pron(case: &str, word: &str, gender: &str) -> Option<&'static str> {
    let base = format!("{case}:{word}");
    SI_PRON
        .get(&base)
        .or_else(|| SI_PRON.get(&format!("{base}:{gender}")))
}

fn si_pronouns(w: &Word<'_>, gender: &str) -> Option<String> {
    if let Some((prefix, pron)) = split_prep_pron(w)
        && let Some(sing) = get_si_pron("acc", pron, gender)
    {
        return Some(format!("{prefix}{sing}"));
    }
    get_si_pron("nom", &w.lowered, gender)
        .or_else(|| get_si_pron("acc", &w.lowered, gender))
        .map(str::to_string)
}

fn si_irregular(w: &Word<'_>, last: &str) -> Option<String> {
    if let Some(sing) = SI_SB_IRREGULAR_CAPS.get(w.last()) {
        return Some(swap(w.text, w.last().len(), sing));
    }
    if let Some(sing) = SI_SB_IRREGULAR.get(last) {
        return Some(swap(w.text, last.len(), sing));
    }
    let dash_joined = last_two_dash_joined(&w.lowered);
    SI_SB_IRREGULAR_COMPOUND
        .get(&dash_joined)
        .map(|sing| swap(w.text, dash_joined.len(), sing))
}

fn si_families(w: &Word<'_>) -> Option<String> {
    if w.lowered.ends_with("mans")
        && (SI_SB_U_MAN_MANS_BYSIZE.ends(&w.lowered) || SI_SB_U_MAN_MANS_CAPS_BYSIZE.ends(w.text))
    {
        return Some(swap(w.text, 1, ""));
    }
    if w.lowered.ends_with("lice") && SI_SB_U_LOUSE_LICE_BYSIZE.contains(&w.lowered) {
        return Some(swap(w.text, 4, "louse"));
    }
    if w.lowered == "dice" {
        return Some("die".to_string());
    }
    apply_endings(w.text, &w.lowered, SI_FAMILIES)
}

fn si_sibilants(w: &Word<'_>, last: &str) -> Option<String> {
    if ends_any(&w.lowered, &["houses", "shoes"])
        || SI_DROP1_CASE.iter().any(|t| t.contains(w.text))
        || SI_DROP1_LOWER.iter().any(|t| t.contains(last))
    {
        return Some(swap(w.text, 1, ""));
    }
    if SI_SB_SINGULAR_S_COMPLETE.contains(last)
        || SI_SB_SINGULAR_S_BYSIZE.ends(&w.lowered)
        || (w.lowered.ends_with("eses") && starts_upper(w.text))
        || SI_SB_Z_ZES.contains(last)
        || SI_SB_ZZES_ZZ.contains(last)
    {
        return Some(swap(w.text, 2, ""));
    }
    if w.lowered.ends_with("zzes") {
        return Some(swap(w.text, 3, ""));
    }
    if SI_SB_CHES_CHE_CASE.contains(w.text) || SI_SB_CHES_CHE.contains(last) {
        return Some(swap(w.text, 1, ""));
    }
    if ends_any(&w.lowered, &["ches", "shes"]) {
        return Some(swap(w.text, 2, ""));
    }
    if SI_SB_XES_XE.contains(last) {
        return Some(swap(w.text, 1, ""));
    }
    w.lowered.ends_with("xes").then(|| swap(w.text, 2, ""))
}

fn si_ves_to_f(w: &Word<'_>, last: &str) -> Option<String> {
    if SI_SB_VES_VE_CASE.contains(w.text) || SI_SB_VES_VE.contains(last) {
        return Some(swap(w.text, 1, ""));
    }
    if !w.lowered.ends_with("ves") {
        return None;
    }
    let stem = slice_end(&w.lowered, 5, 3);
    if matches!(stem, "el" | "al" | "ol" | "ar") || (stem == "ea" && slice_end(w.text, 6, 5) != "d")
    {
        return Some(swap(w.text, 3, "f"));
    }
    matches!(stem, "ni" | "li" | "wi").then(|| swap(w.text, 3, "fe"))
}

fn si_os_to_o(w: &Word<'_>, last: &str) -> Option<String> {
    if w.lowered.ends_with("os")
        && (SI_SB_U_O_OS_COMPLETE.contains(last)
            || SI_SB_U_O_OS_BYSIZE.ends(&w.lowered)
            || ends_any(&w.lowered, &["aos", "eos", "ios", "oos", "uos"]))
    {
        return Some(swap(w.text, 1, ""));
    }
    w.lowered.ends_with("oes").then(|| swap(w.text, 2, ""))
}

impl Engine {
    /// Returns the singular of plural noun `text`, or `None` when already singular.
    pub fn singular_noun(&self, text: &str, count: Count, gender: &str) -> Answer<Option<String>> {
        if !plain(text) {
            return Err(Declined);
        }
        let (pre, word, post) = partition_word(text)?;
        if word.is_empty() {
            return Ok(Some(text.to_string()));
        }
        match self.sinoun(word, count, gender)? {
            Some(sing) => Ok(Some(format!(
                "{pre}{}{post}",
                self.postprocess(word, &sing)
            ))),
            None => Ok(None),
        }
    }

    pub(crate) fn sinoun(&self, word: &str, count: Count, gender: &str) -> Answer<Option<String>> {
        if self.resolve_count(count) == Count::Many {
            return Ok(Some(word.to_string()));
        }
        let gender = if gender.is_empty() {
            self.gender.as_str()
        } else {
            gender
        };
        if !SINGULAR_PRONOUN_GENDERS.contains(gender) {
            return Err(Declined);
        }
        if let Some(value) = self.ud_match(word, &self.singulars) {
            return Ok(Some(value.to_string()));
        }
        if word.is_empty() {
            return Ok(Some(String::new()));
        }
        if SI_SB_OIS_OI_CASE.contains(word) {
            return Ok(Some(swap(word, 1, "")));
        }
        let Some(w) = Word::new(word) else {
            return Err(Declined);
        };
        let last = w.last().to_ascii_lowercase();
        if let Some(res) = self.si_uninflected(&w, &last)? {
            return Ok(Some(res));
        }
        if PL_SB_C_US_US_BYSIZE.contains(&last) {
            return Ok(self.modes.ancient.then(|| word.to_string()));
        }
        if let Some(res) = self.si_compounds(&w, gender)? {
            return Ok(Some(res));
        }
        Ok(si_pronouns(&w, gender)
            .or_else(|| si_irregular(&w, &last))
            .or_else(|| si_families(&w))
            .or_else(|| self.si_assimilated(&w))
            .or_else(|| si_sibilants(&w, &last))
            .or_else(|| si_ves_to_f(&w, &last))
            .or_else(|| self.si_ies_to_y(&w))
            .or_else(|| si_os_to_o(&w, &last))
            .or_else(|| SI_SB_ES_IS.contains(word).then(|| swap(word, 2, "is")))
            .or_else(|| {
                (!w.lowered.ends_with("ss") && w.lowered.ends_with('s')).then(|| swap(word, 1, ""))
            }))
    }

    fn si_uninflected(&self, w: &Word<'_>, last: &str) -> Answer<Option<String>> {
        if PL_SB_UNINFLECTED_COMPLETE.contains(last) {
            if w.parts.len() >= 3
                && let Some(handled) = self.handle_long_compounds(w, Count::One)?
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

    fn si_compounds(&self, w: &Word<'_>, gender: &str) -> Answer<Option<String>> {
        if let Some((head, rest)) = split_postfix_adj(w.text, &w.lowered) {
            let sing = self
                .sinoun(head, Count::One, gender)?
                .unwrap_or_else(|| "False".to_string());
            return Ok(Some(format!("{sing}{rest}")));
        }
        for sep in [' ', '-'] {
            if let Some(res) = handle_prepositional_phrase(&w.lowered, sep, |head| {
                self.sinoun(head, Count::One, gender)
            })? {
                return Ok(Some(res));
            }
        }
        Ok(None)
    }

    fn si_assimilated(&self, w: &Word<'_>) -> Option<String> {
        if let Some(res) = apply_tables(w.text, &w.lowered, UNASSIMILATED) {
            return Some(res);
        }
        if !self.modes.ancient {
            return None;
        }
        if w.lowered.ends_with("trices") {
            return Some(swap(w.text, 3, "x"));
        }
        if ends_any(&w.lowered, &["eaux", "ieux"]) {
            return Some(swap(w.text, 1, ""));
        }
        if w.text.len() > 6 && ends_any(&w.lowered, &["ynges", "inges", "anges"]) {
            return Some(swap(w.text, 3, "x"));
        }
        apply_tables(w.text, &w.lowered, CLASSICAL_ANCIENT)
    }

    fn si_ies_to_y(&self, w: &Word<'_>) -> Option<String> {
        if w.lowered.ends_with("ys")
            && ((w.lowered.len() > 2 && "aeiou".contains(slice_end(&w.lowered, 3, 2)))
                || (self.modes.names && starts_upper(w.text)))
        {
            return Some(swap(w.text, 1, ""));
        }
        w.lowered.ends_with("ies").then(|| swap(w.text, 3, "y"))
    }
}
