//! Compound noun, postfix adjective, denominator, and prepositional phrase helpers.

use crate::engine::{Answer, Count, Declined, Engine};
use crate::tables::PL_PREP_BYSIZE;
use crate::word::{Word, drop_end, starts_any};

fn followed_by(rest: &str, key: &str) -> bool {
    if let Some(after) = rest.strip_prefix('-') {
        return after.starts_with(key);
    }
    rest.starts_with(' ') && rest.trim_start_matches(' ').starts_with(key)
}

pub(crate) fn split_postfix_adj<'a>(word: &'a str, lowered: &str) -> Option<(&'a str, &'a str)> {
    let blocked = starts_any(lowered, &["major", "lieutenant", "brigadier", "adjutant"])
        || lowered.contains("star");
    if !blocked {
        let first_end = lowered.find(' ').unwrap_or(lowered.len());
        for i in (1..=first_end).rev() {
            if lowered
                .get(i..)
                .is_some_and(|rest| followed_by(rest, "general"))
            {
                return word.split_at_checked(i);
            }
        }
    }
    for (head, adj) in [("court", "martial"), ("pound", "force")] {
        if let Some(rest) = lowered.strip_prefix(head)
            && followed_by(rest, adj)
        {
            return word.split_at_checked(head.len());
        }
    }
    None
}

pub(crate) fn find_denominator(lowered: &str) -> Option<usize> {
    let inner = lowered.get(1..lowered.len().saturating_sub(1))?;
    [" per ", " a "]
        .into_iter()
        .filter_map(|pat| inner.rfind(pat).map(|pos| pos + 1))
        .max()
}

pub(crate) fn split_prep_pron<'a>(w: &'a Word<'_>) -> Option<(&'a str, &'a str)> {
    if w.parts.len() != 2 || w.lowered.starts_with(' ') || w.lowered.ends_with(' ') {
        return None;
    }
    let prep = w.lowered.get(..w.first().len())?;
    let pron = w
        .lowered
        .get(w.lowered.len().saturating_sub(w.last().len())..)?;
    PL_PREP_BYSIZE
        .contains(prep)
        .then_some((drop_end(&w.lowered, w.last().len()), pron))
}

pub(crate) fn handle_prepositional_phrase<F>(
    phrase: &str,
    sep: char,
    transform: F,
) -> Answer<Option<String>>
where
    F: FnOnce(&str) -> Answer<Option<String>>,
{
    let parts: Vec<&str> = phrase.split(sep).collect();
    if parts.len() < 3 {
        return Ok(None);
    }
    let Some(pivot) =
        (1..parts.len() - 1).find(|&i| parts.get(i).is_some_and(|p| PL_PREP_BYSIZE.contains(p)))
    else {
        return Ok(None);
    };
    let target = parts
        .get(pivot - 1)
        .copied()
        .filter(|t| !t.is_empty())
        .ok_or(Declined)?;
    let pivot_word = parts.get(pivot).copied().unwrap_or("");
    let transformed = match transform(target)? {
        Some(s) if !s.is_empty() => s,
        _ => target.to_string(),
    };
    let before = parts.get(..pivot - 1).unwrap_or(&[]);
    let after = parts.get(pivot + 1..).unwrap_or(&[]).join(" ");
    let assembled: Vec<String> = transformed
        .split('|')
        .map(|head| {
            let mid = format!("{head}{sep}{pivot_word}{sep}");
            let mut left = Vec::with_capacity(before.len() + 1);
            left.extend_from_slice(before);
            left.push(mid.as_str());
            format!("{}{after}", left.join(" "))
        })
        .collect();
    Ok(Some(assembled.join("|")))
}

impl Engine {
    pub(crate) fn handle_long_compounds(
        &self,
        word: &Word<'_>,
        count: Count,
    ) -> Answer<Option<String>> {
        for (i, pair) in word.parts.windows(2).enumerate() {
            let &[cand, prep] = pair else {
                continue;
            };
            if !PL_PREP_BYSIZE.contains(prep) {
                continue;
            }
            let inflected = if count == Count::One {
                self.sinoun(cand, Count::One, &self.gender)?
                    .unwrap_or_else(|| cand.to_string())
            } else {
                self.plnoun(cand, count)?
            };
            let mut out: Vec<&str> = Vec::with_capacity(word.parts.len());
            out.extend_from_slice(word.parts.get(..i).unwrap_or(&[]));
            out.push(&inflected);
            out.extend_from_slice(word.parts.get(i + 1..).unwrap_or(&[]));
            return Ok(Some(out.join(" ")));
        }
        Ok(None)
    }
}
