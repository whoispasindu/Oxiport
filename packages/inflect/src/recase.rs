//! Word partitioning, classical choice resolution, and recasing.

use crate::engine::{Answer, Declined, Engine};

pub(crate) fn partition_word(text: &str) -> Answer<(&str, &str, &str)> {
    if text.is_empty() {
        return Ok(("", "", ""));
    }
    let Some(start) = text.bytes().position(|b| b != b' ') else {
        return Err(Declined);
    };
    let Some(end) = text.bytes().rposition(|b| b != b' ') else {
        return Err(Declined);
    };
    let pre = text.get(..start).ok_or(Declined)?;
    let word = text.get(start..=end).ok_or(Declined)?;
    let post = text.get(end + 1..).ok_or(Declined)?;
    Ok((pre, word, post))
}

pub(crate) fn capitalize(text: &str) -> String {
    let mut out = text.to_ascii_lowercase();
    if let Some(first) = out.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    out
}

impl Engine {
    pub(crate) fn postprocess(&self, orig: &str, inflected: &str) -> String {
        let choice = usize::from(self.modes.all);
        let result: Vec<&str> = if let Some((first, rest)) = inflected.split_once('|') {
            let second = rest.split('|').next().unwrap_or(rest);
            if first.split(' ').count() == second.split(' ').count() {
                inflected
                    .split('|')
                    .nth(choice)
                    .unwrap_or(first)
                    .split(' ')
                    .collect()
            } else {
                inflected
                    .split(' ')
                    .map(|word| word.split('|').nth(choice).unwrap_or(word))
                    .collect()
            }
        } else {
            inflected.split(' ').collect()
        };

        let originals: Vec<&str> = orig.split(' ').collect();
        let mut out: Vec<String> = originals
            .iter()
            .zip(result.iter())
            .map(|(&original, &word)| self.recase(original, word))
            .collect();
        for &word in result.iter().skip(originals.len()) {
            out.push(word.to_string());
        }
        out.join(" ")
    }

    fn recase(&self, original: &str, inflected: &str) -> String {
        if self.preserve.iter().any(|word| word == original) {
            return inflected.to_string();
        }
        if original.bytes().all(|b| !b.is_ascii_lowercase()) {
            return inflected.to_ascii_uppercase();
        }
        if original == capitalize(original) {
            return capitalize(inflected);
        }
        inflected.to_string()
    }
}
