//! chrF and chrF++ reference preparation and corpus statistics.

use std::borrow::Cow;

use crate::ngrams::{Matcher, Trie, Vocab};
use crate::space::{is_space, split_words};
use crate::stop::{Found, Stop, Watch};

const EPS: f64 = 1e-16;

/// Scoring options of a `CHRF` instance.
#[derive(Debug, Clone, Copy)]
pub struct ChrfOpts {
    pub char_order: usize,
    pub word_order: usize,
    pub factor: f64,
    pub lowercase: bool,
    pub whitespace: bool,
    pub eps_smoothing: bool,
}

#[derive(Debug, Clone)]
struct ChrfSingle {
    char_trie: Trie,
    char_len: usize,
    word_trie: Trie,
    word_len: usize,
}

/// Prepared references for one chrF segment.
#[derive(Debug, Clone)]
pub struct ChrfSegment {
    word_vocab: Vocab,
    refs: Vec<ChrfSingle>,
}

/// Separates leading or trailing ASCII punctuation from words, matching `CHRF._remove_punctuation`.
pub fn remove_punctuation(sent: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for word in split_words(sent) {
        let bytes = word.as_bytes();
        if bytes.len() <= 1 {
            out.push(word);
            continue;
        }
        let last = bytes.last().copied().unwrap_or(0);
        let first = bytes.first().copied().unwrap_or(0);
        if last.is_ascii_punctuation() {
            if let Some((head, tail)) = word.split_at_checked(word.len() - 1) {
                out.push(head);
                out.push(tail);
            }
        } else if first.is_ascii_punctuation() {
            if let Some((head, tail)) = word.split_at_checked(1) {
                out.push(head);
                out.push(tail);
            }
        } else {
            out.push(word);
        }
    }
    out
}

fn char_tokens(sent: &str, whitespace: bool, buf: &mut Vec<u32>) {
    buf.clear();
    if whitespace {
        buf.extend(sent.chars().map(|c| c as u32));
    } else {
        buf.extend(sent.chars().filter(|&c| !is_space(c)).map(|c| c as u32));
    }
}

fn lowercase_ascii(sent: &str, lowercase: bool) -> Cow<'_, str> {
    if lowercase && sent.is_ascii() {
        Cow::Owned(sent.to_ascii_lowercase())
    } else {
        Cow::Borrowed(sent)
    }
}

/// Computes the F-score in the exact floating-point order of `CHRF._compute_f_score`.
pub fn compute_f_score(stats: &[usize], order: usize, factor: f64, eps_smoothing: bool) -> f64 {
    let (mut score, mut avg_prec, mut avg_rec) = (0.0, 0.0, 0.0);
    let mut effective_order = 0usize;
    for i in 0..order {
        let n_hyp = stats.get(3 * i).copied().unwrap_or(0);
        let n_ref = stats.get(3 * i + 1).copied().unwrap_or(0);
        let n_match = stats.get(3 * i + 2).copied().unwrap_or(0);
        let prec = if n_hyp > 0 {
            n_match as f64 / n_hyp as f64
        } else {
            EPS
        };
        let rec = if n_ref > 0 {
            n_match as f64 / n_ref as f64
        } else {
            EPS
        };
        let denom = factor * prec + rec;
        score += if denom > 0.0 {
            (1.0 + factor) * prec * rec / denom
        } else {
            EPS
        };
        if n_hyp > 0 && n_ref > 0 {
            avg_prec += prec;
            avg_rec += rec;
            effective_order += 1;
        }
    }
    if eps_smoothing {
        return 100.0 * score / order as f64;
    }
    if effective_order == 0 {
        return 0.0;
    }
    avg_prec /= effective_order as f64;
    avg_rec /= effective_order as f64;
    if avg_prec + avg_rec != 0.0 {
        let mut out = (1.0 + factor) * avg_prec * avg_rec;
        out /= (factor * avg_prec) + avg_rec;
        100.0 * out
    } else {
        0.0
    }
}

fn build_segment(
    refs: &[String],
    char_order: usize,
    word_order: usize,
    whitespace: bool,
) -> Found<ChrfSegment> {
    let mut word_vocab = Vocab::default();
    let mut built = Vec::with_capacity(refs.len());
    let mut buf = Vec::new();
    for text in refs {
        char_tokens(text, whitespace, &mut buf);
        let char_len = buf.len();
        let mut char_trie = Trie::new(char_order);
        char_trie.add_single(&buf);
        let mut word_trie = Trie::new(word_order);
        let mut word_len = 0;
        if word_order > 0 {
            buf.clear();
            for word in remove_punctuation(text) {
                buf.push(word_vocab.intern(word).ok_or(Stop::NotMine)?);
            }
            word_len = buf.len();
            word_trie.add_single(&buf);
        }
        built.push(ChrfSingle {
            char_trie,
            char_len,
            word_trie,
            word_len,
        });
    }
    Ok(ChrfSegment {
        word_vocab,
        refs: built,
    })
}

fn fill_order_stats(hyp_len: usize, ref_len: usize, matched: &[usize], dest: &mut Vec<usize>) {
    for (order, &hit) in matched.iter().enumerate() {
        let ref_count = ref_len.saturating_sub(order);
        let hyp_count = if ref_count > 0 {
            hyp_len.saturating_sub(order)
        } else {
            0
        };
        dest.extend([hyp_count, ref_count, hit]);
    }
}

fn score_segment(
    hyp: &str,
    segment: &ChrfSegment,
    opts: ChrfOpts,
    matcher: &mut Matcher,
) -> Vec<usize> {
    let order = opts.char_order + opts.word_order;
    let mut hyp_chars = Vec::new();
    char_tokens(hyp, opts.whitespace, &mut hyp_chars);
    let mut hyp_words = Vec::new();
    if opts.word_order > 0 {
        for word in remove_punctuation(hyp) {
            hyp_words.push(segment.word_vocab.lookup(word));
        }
    }
    let (mut best_stats, mut best_score) = (Vec::new(), -1.0);
    let (mut char_hits, mut word_hits) =
        (vec![0usize; opts.char_order], vec![0usize; opts.word_order]);
    let mut cur = Vec::with_capacity(3 * order);
    for single in &segment.refs {
        cur.clear();
        if opts.char_order > 0 {
            char_hits.fill(0);
            single
                .char_trie
                .count_matches(&hyp_chars, matcher, &mut char_hits);
            fill_order_stats(hyp_chars.len(), single.char_len, &char_hits, &mut cur);
        }
        if opts.word_order > 0 {
            word_hits.fill(0);
            single
                .word_trie
                .count_matches(&hyp_words, matcher, &mut word_hits);
            fill_order_stats(hyp_words.len(), single.word_len, &word_hits, &mut cur);
        }
        let score = compute_f_score(&cur, order, opts.factor, opts.eps_smoothing);
        if score > best_score {
            best_score = score;
            best_stats.clear();
            best_stats.extend_from_slice(&cur);
        }
    }
    best_stats
}

/// Prepares chrF references and returns preprocessed strings plus tries.
pub fn prepare_refs(
    raw_refs: &[Vec<String>],
    opts: ChrfOpts,
    watch: &mut Watch,
) -> Found<(Vec<Vec<String>>, Vec<ChrfSegment>)> {
    let mut segments = Vec::with_capacity(raw_refs.len());
    let mut prepared = Vec::with_capacity(raw_refs.len());
    for seg_refs in raw_refs {
        watch.step()?;
        let lines: Vec<String> = seg_refs
            .iter()
            .map(|r| lowercase_ascii(r, opts.lowercase).into_owned())
            .collect();
        prepared.push(build_segment(
            &lines,
            opts.char_order,
            opts.word_order,
            opts.whitespace,
        )?);
        segments.push(lines);
    }
    Ok((segments, prepared))
}

/// Scores hypotheses against already prepared chrF references.
pub fn score_with_prepared(
    hyps: &[String],
    prepared: &[ChrfSegment],
    opts: ChrfOpts,
    watch: &mut Watch,
) -> Found<Vec<Vec<usize>>> {
    let mut out = Vec::with_capacity(hyps.len().min(prepared.len()));
    let mut matcher = Matcher::default();
    for (hyp, seg) in hyps.iter().zip(prepared.iter()) {
        watch.step()?;
        let clean = lowercase_ascii(hyp, opts.lowercase);
        out.push(score_segment(&clean, seg, opts, &mut matcher));
    }
    Ok(out)
}

/// Scores hypotheses directly against chrF references.
pub fn score_direct(
    hyps: &[String],
    refs: &[Vec<String>],
    opts: ChrfOpts,
    watch: &mut Watch,
) -> Found<Vec<Vec<usize>>> {
    let mut out = Vec::with_capacity(hyps.len().min(refs.len()));
    let mut matcher = Matcher::default();
    let mut buf = Vec::new();
    for (hyp, seg_refs) in hyps.iter().zip(refs.iter()) {
        watch.step()?;
        buf.clear();
        for r in seg_refs {
            buf.push(lowercase_ascii(r, opts.lowercase).into_owned());
        }
        let seg = build_segment(&buf, opts.char_order, opts.word_order, opts.whitespace)?;
        let clean = lowercase_ascii(hyp, opts.lowercase);
        out.push(score_segment(&clean, &seg, opts, &mut matcher));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_punctuation_like_original() {
        assert_eq!(
            remove_punctuation("(hi) a, b! ?"),
            ["(hi", ")", "a", ",", "b", "!", "?"]
        );
        assert_eq!(remove_punctuation("(hello"), ["(", "hello"]);
    }

    #[test]
    fn computes_chrf_stats_and_f_score() {
        let opts = ChrfOpts {
            char_order: 6,
            word_order: 0,
            factor: 9.0,
            lowercase: false,
            whitespace: false,
            eps_smoothing: true,
        };
        let mut watch = Watch::default();
        let stats = score_direct(
            &["a b c".to_owned()],
            &[vec!["abc".to_owned()]],
            opts,
            &mut watch,
        );
        let row = stats.ok().and_then(|mut v| v.pop()).unwrap_or_default();
        assert!((compute_f_score(&row, 6, 9.0, true) - 50.0).abs() < 1e-9);
    }
}
