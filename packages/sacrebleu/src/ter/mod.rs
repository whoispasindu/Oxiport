//! Translation Edit Rate (TER) corpus scoring and direct edit-rate entry point.

pub mod distance;
pub mod shift;

use std::collections::HashMap;

use crate::space::{rstrip, split_words};
use crate::stop::{Found, Stop, Watch};
use crate::ter::distance::{INF, Matrix};
use crate::ter::shift::{MAX_SHIFT_CANDIDATES, best_shift};
use crate::tokenize::{TerTokOpts, tokenize_tercom};

/// Prepared reference word lists for one TER segment.
#[derive(Debug, Clone)]
pub struct TerSegment {
    ref_words: Vec<Vec<String>>,
}

/// Computes `(total_edits, n_words_ref)` for integer-coded hypothesis and reference words.
pub fn edit_rate(words_hyp: &[u32], words_ref: &[u32], watch: &mut Watch) -> Found<(i64, usize)> {
    let n_r = words_ref.len();
    let n_h = words_hyp.len();
    if n_r == 0 {
        return Ok((n_h as i64, 0));
    }
    if n_h == 0 {
        return Ok((n_r as i64, n_r));
    }
    let mut mat = Matrix::new(n_h, n_r)?;
    let mut current = words_hyp.to_vec();
    let mut pre_score = mat.update_from(0, &current, words_ref, watch)?;
    let mut shifts = 0i64;
    let mut checked = 0usize;
    loop {
        let alignment = mat.alignment()?;
        let (delta, shifted, next_checked) = best_shift(
            &current, words_ref, &mut mat, pre_score, &alignment, checked, watch,
        )?;
        checked = next_checked;
        if checked >= MAX_SHIFT_CANDIDATES || delta <= 0 {
            break;
        }
        let prefix = current
            .iter()
            .zip(shifted.iter())
            .take_while(|(a, b)| a == b)
            .count();
        shifts += 1;
        current = shifted;
        pre_score = mat.update_from(prefix, &current, words_ref, watch)?;
    }
    Ok((shifts + pre_score, n_r))
}

/// Maps two string word lists to integer ids and computes `(total_edits, n_words_ref)`.
pub fn edit_rate_strings(
    words_hyp: &[&str],
    words_ref: &[&str],
    watch: &mut Watch,
) -> Found<(i64, usize)> {
    if words_ref.is_empty() {
        return Ok((words_hyp.len() as i64, 0));
    }
    if words_hyp.is_empty() {
        return Ok((words_ref.len() as i64, words_ref.len()));
    }
    let mut vocab: HashMap<&str, u32> = HashMap::with_capacity(words_hyp.len() + words_ref.len());
    let mut hyp_ids = Vec::with_capacity(words_hyp.len());
    let mut ref_ids = Vec::with_capacity(words_ref.len());
    for &w in words_hyp {
        let next = u32::try_from(vocab.len()).map_err(|_| Stop::NotMine)?;
        let id = *vocab.entry(w).or_insert(next);
        hyp_ids.push(id);
    }
    for &w in words_ref {
        let next = u32::try_from(vocab.len()).map_err(|_| Stop::NotMine)?;
        let id = *vocab.entry(w).or_insert(next);
        ref_ids.push(id);
    }
    edit_rate(&hyp_ids, &ref_ids, watch)
}

fn preprocess_ter(sent: &str, opts: TerTokOpts) -> String {
    tokenize_tercom(rstrip(sent), opts)
}

fn words_of(text: &str) -> Vec<String> {
    split_words(text).map(str::to_owned).collect()
}

fn score_segment(
    hyp_text: &str,
    ref_words: &[Vec<String>],
    watch: &mut Watch,
) -> Found<(i64, f64)> {
    let hyp_words: Vec<&str> = split_words(hyp_text).collect();
    let mut best_edits = INF;
    let mut ref_lengths = 0usize;
    for r_words in ref_words {
        let refs: Vec<&str> = r_words.iter().map(String::as_str).collect();
        let (edits, r_len) = edit_rate_strings(&hyp_words, &refs, watch)?;
        ref_lengths = ref_lengths.saturating_add(r_len);
        if edits < best_edits {
            best_edits = edits;
        }
    }
    let avg_ref_len = ref_lengths as f64 / ref_words.len() as f64;
    Ok((best_edits, avg_ref_len))
}

/// Prepares TER references using Rust `TercomTokenizer` (tokenizing references twice).
pub fn prepare_refs_rust(
    raw_refs: &[Vec<String>],
    opts: TerTokOpts,
    watch: &mut Watch,
) -> Found<(Vec<Vec<String>>, Vec<TerSegment>)> {
    let mut segments = Vec::with_capacity(raw_refs.len());
    let mut prepared = Vec::with_capacity(raw_refs.len());
    for seg_refs in raw_refs {
        watch.step()?;
        let once: Vec<String> = seg_refs.iter().map(|r| preprocess_ter(r, opts)).collect();
        let ref_words: Vec<Vec<String>> = once
            .iter()
            .map(|r| words_of(&preprocess_ter(r, opts)))
            .collect();
        segments.push(once);
        prepared.push(TerSegment { ref_words });
    }
    Ok((segments, prepared))
}

/// Builds `TerSegment` entries from already twice-preprocessed reference strings.
pub fn prepare_refs_pretokenized(twice_refs: &[Vec<String>]) -> Vec<TerSegment> {
    twice_refs
        .iter()
        .map(|seg| TerSegment {
            ref_words: seg.iter().map(|r| words_of(r)).collect(),
        })
        .collect()
}

/// Scores hypotheses against already prepared TER references.
pub fn score_with_prepared(
    hyps: &[String],
    prepared: &[TerSegment],
    rust_opts: Option<TerTokOpts>,
    watch: &mut Watch,
) -> Found<Vec<(i64, f64)>> {
    let count = hyps.len().min(prepared.len());
    let mut out = Vec::with_capacity(count);
    for (hyp, seg) in hyps.iter().zip(prepared.iter()) {
        watch.step()?;
        let stats = match rust_opts {
            Some(opts) => score_segment(&preprocess_ter(hyp, opts), &seg.ref_words, watch)?,
            None => score_segment(hyp, &seg.ref_words, watch)?,
        };
        out.push(stats);
    }
    Ok(out)
}

/// Scores hypotheses directly against TER references.
pub fn score_direct(
    hyps: &[String],
    refs: &[Vec<String>],
    rust_opts: Option<TerTokOpts>,
    watch: &mut Watch,
) -> Found<Vec<(i64, f64)>> {
    let count = hyps.len().min(refs.len());
    let mut out = Vec::with_capacity(count);
    for (hyp, seg_refs) in hyps.iter().zip(refs.iter()) {
        watch.step()?;
        let stats = match rust_opts {
            Some(opts) => {
                let ref_words: Vec<Vec<String>> = seg_refs
                    .iter()
                    .map(|r| {
                        let once = preprocess_ter(r, opts);
                        words_of(&preprocess_ter(&once, opts))
                    })
                    .collect();
                score_segment(&preprocess_ter(hyp, opts), &ref_words, watch)?
            }
            None => {
                let ref_words: Vec<Vec<String>> = seg_refs.iter().map(|r| words_of(r)).collect();
                score_segment(hyp, &ref_words, watch)?
            }
        };
        out.push(stats);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_shift_ter() {
        let mut watch = Watch::default();
        let h = ["d", "e", "f", "g", "h", "a", "b", "c"];
        let r = ["a", "b", "c", "d", "e", "f", "g", "h"];
        assert_eq!(edit_rate_strings(&h, &r, &mut watch).ok(), Some((1, 8)));
        assert_eq!(
            edit_rate_strings(&["a"], &[], &mut watch).ok(),
            Some((1, 0))
        );
        assert_eq!(
            edit_rate_strings(&[], &["a"], &mut watch).ok(),
            Some((1, 1))
        );
        assert_eq!(edit_rate_strings(&[], &[], &mut watch).ok(), Some((0, 0)));
    }
}
