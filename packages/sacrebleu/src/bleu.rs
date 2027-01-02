//! BLEU reference preparation and corpus statistics.

use crate::ngrams::{Matcher, Trie, Vocab};
use crate::space::{rstrip, split_words};
use crate::stop::{Found, Stop, Watch};
use crate::tokenize::{TokKind, apply_bleu};

/// Prepared reference data for one BLEU segment.
#[derive(Debug, Clone)]
pub struct BleuRef {
    vocab: Vocab,
    trie: Trie,
    ref_lens: Vec<usize>,
}

/// Preprocesses a raw sentence for BLEU (non-ASCII must already be lowercased if needed).
pub fn preprocess_text(sent: &str, lowercase: bool, tok: TokKind) -> String {
    if lowercase && sent.is_ascii() {
        let lowered = sent.to_ascii_lowercase();
        apply_bleu(tok, rstrip(&lowered))
    } else {
        apply_bleu(tok, rstrip(sent))
    }
}

fn build_segment(refs: &[String], max_order: usize) -> Found<BleuRef> {
    let mut vocab = Vocab::default();
    let mut trie = Trie::new(max_order);
    let mut ref_lens = Vec::with_capacity(refs.len());
    let mut tokens = Vec::new();
    let mut local = Vec::new();
    let mut touched = Vec::new();
    for (idx, text) in refs.iter().enumerate() {
        tokens.clear();
        for word in split_words(text) {
            let id = vocab.intern(word).ok_or(Stop::NotMine)?;
            tokens.push(id);
        }
        ref_lens.push(tokens.len());
        if idx == 0 {
            trie.add_single(&tokens);
        } else {
            trie.add_max(&tokens, &mut local, &mut touched);
        }
    }
    Ok(BleuRef {
        vocab,
        trie,
        ref_lens,
    })
}

fn closest_ref_len(hyp_len: usize, ref_lens: &[usize]) -> usize {
    let mut best_diff = usize::MAX;
    let mut best_len = usize::MAX;
    for &ref_len in ref_lens {
        let diff = hyp_len.abs_diff(ref_len);
        if diff < best_diff || (diff == best_diff && ref_len < best_len) {
            best_diff = diff;
            best_len = ref_len;
        }
    }
    best_len
}

fn score_segment(
    hyp: &str,
    segment: &BleuRef,
    max_order: usize,
    matcher: &mut Matcher,
    tokens: &mut Vec<u32>,
) -> Vec<usize> {
    tokens.clear();
    for word in split_words(hyp) {
        tokens.push(segment.vocab.lookup(word));
    }
    let hyp_len = tokens.len();
    let ref_len = closest_ref_len(hyp_len, &segment.ref_lens);
    let mut stats = vec![0usize; 2 + 2 * max_order];
    if let Some(slot) = stats.get_mut(0) {
        *slot = hyp_len;
    }
    if let Some(slot) = stats.get_mut(1) {
        *slot = ref_len;
    }
    if let Some(correct) = stats.get_mut(2..2 + max_order) {
        segment.trie.count_matches(tokens, matcher, correct);
    }
    if let Some(total) = stats.get_mut(2 + max_order..2 + 2 * max_order) {
        for (order, slot) in total.iter_mut().enumerate() {
            *slot = hyp_len.saturating_sub(order);
        }
    }
    stats
}

/// Builds prepared reference tries and keeps the preprocessed strings for cache inspection.
pub fn prepare_refs(
    raw_refs: &[Vec<String>],
    lowercase: bool,
    tok: TokKind,
    max_order: usize,
    already_preprocessed: bool,
    watch: &mut Watch,
) -> Found<(Vec<Vec<String>>, Vec<BleuRef>)> {
    let mut segments = Vec::with_capacity(raw_refs.len());
    let mut prepared = Vec::with_capacity(raw_refs.len());
    for seg_refs in raw_refs {
        watch.step()?;
        let lines: Vec<String> = if already_preprocessed {
            seg_refs.clone()
        } else {
            seg_refs
                .iter()
                .map(|r| preprocess_text(r, lowercase, tok))
                .collect()
        };
        prepared.push(build_segment(&lines, max_order)?);
        segments.push(lines);
    }
    Ok((segments, prepared))
}

/// Scores hypotheses against already prepared reference tries.
pub fn score_with_prepared(
    hyps: &[String],
    prepared: &[BleuRef],
    lowercase: bool,
    tok: TokKind,
    max_order: usize,
    already_preprocessed: bool,
    watch: &mut Watch,
) -> Found<Vec<Vec<usize>>> {
    let count = hyps.len().min(prepared.len());
    let mut out = Vec::with_capacity(count);
    let mut matcher = Matcher::default();
    let mut tokens = Vec::new();
    for (hyp, seg) in hyps.iter().zip(prepared.iter()) {
        watch.step()?;
        let stats = if already_preprocessed {
            score_segment(hyp, seg, max_order, &mut matcher, &mut tokens)
        } else {
            let clean = preprocess_text(hyp, lowercase, tok);
            score_segment(&clean, seg, max_order, &mut matcher, &mut tokens)
        };
        out.push(stats);
    }
    Ok(out)
}

/// Scores hypotheses directly against raw (or already preprocessed) references.
pub fn score_direct(
    hyps: &[String],
    refs: &[Vec<String>],
    lowercase: bool,
    tok: TokKind,
    max_order: usize,
    already_preprocessed: bool,
    watch: &mut Watch,
) -> Found<Vec<Vec<usize>>> {
    let count = hyps.len().min(refs.len());
    let mut out = Vec::with_capacity(count);
    let mut matcher = Matcher::default();
    let mut tokens = Vec::new();
    let mut buf = Vec::new();
    for (hyp, seg_refs) in hyps.iter().zip(refs.iter()) {
        watch.step()?;
        let prepared = if already_preprocessed {
            build_segment(seg_refs, max_order)?
        } else {
            buf.clear();
            for r in seg_refs {
                buf.push(preprocess_text(r, lowercase, tok));
            }
            build_segment(&buf, max_order)?
        };
        let stats = if already_preprocessed {
            score_segment(hyp, &prepared, max_order, &mut matcher, &mut tokens)
        } else {
            let clean = preprocess_text(hyp, lowercase, tok);
            score_segment(&clean, &prepared, max_order, &mut matcher, &mut tokens)
        };
        out.push(stats);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_bleu_segment_stats() {
        let hyps = vec!["am I am a character sequence".to_owned()];
        let refs = vec![vec!["I am a symbol string sequence a a".to_owned()]];
        let mut watch = Watch::default();
        let stats = score_direct(&hyps, &refs, false, TokKind::None, 4, false, &mut watch);
        assert_eq!(stats.ok(), Some(vec![vec![6, 8, 4, 2, 1, 0, 6, 5, 4, 3]]));
    }

    #[test]
    fn breaks_ref_len_ties_to_shorter() {
        assert_eq!(closest_ref_len(5, &[7, 3, 8]), 3);
        assert_eq!(closest_ref_len(5, &[6, 4]), 4);
    }
}
