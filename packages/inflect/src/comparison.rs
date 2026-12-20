//! Word comparison across singular and plural forms.

use crate::engine::{Answer, Declined, Engine, Modes, plain};
use crate::table::Table;
use crate::tables::{
    PL_SB_C_A_AE_BYSIZE, PL_SB_C_A_ATA_BYSIZE, PL_SB_C_EN_INA_BYSIZE, PL_SB_C_EX_ICES_BYSIZE,
    PL_SB_C_I_BYSIZE, PL_SB_C_IM_BYSIZE, PL_SB_C_IS_IDES_COMPLETE, PL_SB_C_IS_IDES_ENDINGS,
    PL_SB_C_IX_ICES_BYSIZE, PL_SB_C_O_I_BYSIZE, PL_SB_C_ON_A_BYSIZE, PL_SB_C_UM_A_BYSIZE,
    PL_SB_C_US_I_BYSIZE, PL_SB_IRREGULAR, PL_SB_IRREGULAR_CAPS,
};
use crate::word::{Word, drop_end};

/// Which inflection forms `Engine::compare` checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Any,
    Noun,
    Verb,
    Adjective,
}

static STEM_ENDINGS: &[(&Table, usize, &str, &str)] = &[
    (&PL_SB_C_A_ATA_BYSIZE, 1, "as", "ata"),
    (&PL_SB_C_IS_IDES_COMPLETE, 2, "is", "ides"),
    (&PL_SB_C_A_AE_BYSIZE, 0, "s", "e"),
    (&PL_SB_C_EN_INA_BYSIZE, 2, "ens", "ina"),
    (&PL_SB_C_UM_A_BYSIZE, 2, "ums", "a"),
    (&PL_SB_C_US_I_BYSIZE, 2, "uses", "i"),
    (&PL_SB_C_ON_A_BYSIZE, 2, "ons", "a"),
    (&PL_SB_C_O_I_BYSIZE, 1, "os", "i"),
    (&PL_SB_C_EX_ICES_BYSIZE, 2, "exes", "ices"),
    (&PL_SB_C_IX_ICES_BYSIZE, 2, "ixes", "ices"),
    (&PL_SB_C_I_BYSIZE, 0, "s", "i"),
    (&PL_SB_C_IM_BYSIZE, 0, "s", "im"),
];

const WILD_ENDINGS: &[(&str, usize, &str, &str)] = &[
    ("eau", 3, "s", "x"),
    ("ieu", 3, "s", "x"),
    ("tri", 3, "xes", "ces"),
    ("yn", 4, "xes", "ges"),
    ("in", 4, "xes", "ges"),
    ("an", 4, "xes", "ges"),
];

fn stem_pair_dir(last1: &str, last2: &str, stem: &str, end1: &str, end2: &str) -> bool {
    last1
        .strip_suffix(end1)
        .is_some_and(|left| left.ends_with(stem))
        && last2
            .strip_prefix(stem)
            .is_some_and(|right| right.starts_with(end2))
}

fn stem_pair(last1: &str, last2: &str, stem: &str, end1: &str, end2: &str) -> bool {
    stem_pair_dir(last1, last2, stem, end1, end2) || stem_pair_dir(last1, last2, stem, end2, end1)
}

fn wild_pair_dir(
    last1: &str,
    last2: &str,
    suffix: &str,
    min_len: usize,
    end1: &str,
    end2: &str,
) -> bool {
    let Some(base1) = last1.strip_suffix(end1) else {
        return false;
    };
    if base1.len() < min_len || !base1.ends_with(suffix) {
        return false;
    }
    (0..=base1.len() - min_len).any(|start| {
        base1
            .get(start..)
            .and_then(|stem| last2.strip_prefix(stem))
            .is_some_and(|rest| rest.starts_with(end2))
    })
}

fn wild_pair(
    last1: &str,
    last2: &str,
    suffix: &str,
    min_len: usize,
    end1: &str,
    end2: &str,
) -> bool {
    wild_pair_dir(last1, last2, suffix, min_len, end1, end2)
        || wild_pair_dir(last1, last2, suffix, min_len, end2, end1)
}

fn check_plurals_n(first: &str, second: &str) -> Answer<bool> {
    let (w1, w2) = (
        Word::new(first).ok_or(Declined)?,
        Word::new(second).ok_or(Declined)?,
    );
    let (l1, l2) = (w1.last(), w2.last());
    let pair = format!("{l1}|{l2}");
    Ok([PL_SB_IRREGULAR.0, PL_SB_IRREGULAR_CAPS.0]
        .into_iter()
        .flatten()
        .any(|&(_, v)| v == pair)
        || STEM_ENDINGS.iter().any(|&(table, cut, e1, e2)| {
            table
                .0
                .iter()
                .flat_map(|&(_, words)| words)
                .any(|&word| stem_pair(l1, l2, drop_end(word, cut), e1, e2))
        })
        || PL_SB_C_IS_IDES_ENDINGS
            .0
            .iter()
            .flat_map(|&(_, words)| words)
            .any(|&word| {
                let suffix = drop_end(word, 2);
                wild_pair(l1, l2, suffix, suffix.len(), "is", "ides")
            })
        || WILD_ENDINGS
            .iter()
            .any(|&(suf, min, e1, e2)| wild_pair(l1, l2, suf, min, e1, e2)))
}

fn strip_possessive(word: &str) -> Option<&str> {
    word.strip_suffix("'s")
        .or_else(|| word.strip_suffix('\''))
        .filter(|s| !s.is_empty())
}

fn check_plurals_adj(first: &str, second: &str) -> Answer<bool> {
    let (Some(w1), Some(w2)) = (strip_possessive(first), strip_possessive(second)) else {
        return Ok(false);
    };
    Ok(check_plurals_n(w1, w2)? || check_plurals_n(w2, w1)?)
}

impl Engine {
    /// Compares `first` and `second` for equality regardless of plurality.
    pub fn compare(&self, first: &str, second: &str, kind: Kind) -> Answer<Option<&'static str>> {
        if !plain(first) || !plain(second) {
            return Err(Declined);
        }
        match kind {
            Kind::Any => {
                for sub in [Kind::Noun, Kind::Verb, Kind::Adjective] {
                    if let Some(res) = self.plequal(first, second, sub)? {
                        return Ok(Some(res));
                    }
                }
                Ok(None)
            }
            sub => self.plequal(first, second, sub),
        }
    }

    fn plural_by_kind(&self, word: &str, kind: Kind) -> Answer<String> {
        match kind {
            Kind::Noun => self.plural_noun(word, self.default),
            Kind::Verb => self.plural_verb(word, self.default, false),
            Kind::Adjective => self.plural_adj(word, self.default),
            Kind::Any => Err(Declined),
        }
    }

    fn plequal(&self, first: &str, second: &str, kind: Kind) -> Answer<Option<&'static str>> {
        if first == second {
            return Ok(Some("eq"));
        }
        let mut probe = self.clone();
        for modes in [Modes::ALL, Modes::NONE] {
            probe.modes = modes;
            if first == probe.plural_by_kind(second, kind)? {
                return Ok(Some("p:s"));
            }
            if probe.plural_by_kind(first, kind)? == second {
                return Ok(Some("s:p"));
            }
        }
        let both_plural = match kind {
            Kind::Noun => check_plurals_n(first, second)? || check_plurals_n(second, first)?,
            Kind::Adjective => check_plurals_adj(first, second)?,
            _ => false,
        };
        Ok(both_plural.then_some("p:p"))
    }
}
