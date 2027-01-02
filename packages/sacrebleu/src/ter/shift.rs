//! Tercom shift search for TER.

use crate::stop::{Found, Watch};
use crate::ter::distance::{Alignment, Matrix};

/// Maximum length of a shifted phrase, matching `lib_ter._MAX_SHIFT_SIZE`.
pub const MAX_SHIFT_SIZE: usize = 10;
/// Maximum distance between matching starts, matching `lib_ter._MAX_SHIFT_DIST`.
pub const MAX_SHIFT_DIST: usize = 50;
/// Maximum evaluated shift candidates across all rounds, matching `lib_ter._MAX_SHIFT_CANDIDATES`.
pub const MAX_SHIFT_CANDIDATES: usize = 1000;

/// Copies `words` into `out` with the slice `start..start+length` moved to `target`.
pub fn perform_shift(
    words: &[u32],
    start: usize,
    length: usize,
    target: usize,
    out: &mut Vec<u32>,
) {
    out.clear();
    let n = words.len();
    let end_match = (start + length).min(n);
    if target < start {
        append_slice(out, words, 0, target);
        append_slice(out, words, start, end_match);
        append_slice(out, words, target, start);
        append_slice(out, words, end_match, n);
    } else if target > end_match {
        append_slice(out, words, 0, start);
        append_slice(out, words, end_match, target.min(n));
        append_slice(out, words, start, end_match);
        append_slice(out, words, target.min(n), n);
    } else {
        let cut = length.saturating_add(target).min(n);
        append_slice(out, words, 0, start);
        append_slice(out, words, end_match, cut);
        append_slice(out, words, start, end_match);
        append_slice(out, words, cut, n);
    }
}

fn append_slice(out: &mut Vec<u32>, src: &[u32], lo: usize, hi: usize) {
    if lo < hi
        && let Some(slice) = src.get(lo..hi)
    {
        out.extend_from_slice(slice);
    }
}

fn has_any_err(err: &[u8], start: usize, length: usize) -> bool {
    err.get(start..start + length)
        .is_some_and(|slice| slice.iter().any(|&v| v != 0))
}

fn common_prefix(a: &[u32], b: &[u32], hint: usize) -> usize {
    let mut i = hint.min(a.len()).min(b.len());
    while i < a.len() && i < b.len() && a.get(i) == b.get(i) {
        i += 1;
    }
    i
}

type Key = (i64, usize, isize, isize);

struct Search<'a> {
    words_h: &'a [u32],
    words_r: &'a [u32],
    alignment: &'a Alignment,
    mat: &'a mut Matrix,
    pre_score: i64,
    cand: Vec<u32>,
    best_key: Option<Key>,
    best_words: Vec<u32>,
    checked: usize,
}

impl Search<'_> {
    fn try_span(
        &mut self,
        start_h: usize,
        start_r: usize,
        length: usize,
        watch: &mut Watch,
    ) -> Found<()> {
        let n_r = self.alignment.align.len();
        let mut prev_idx = -1isize;
        for offset in -1isize..(length as isize) {
            let pos = start_r as isize + offset;
            let idx = if pos == -1 {
                0usize
            } else if pos >= 0 && (pos as usize) < n_r {
                let aligned = self
                    .alignment
                    .align
                    .get(pos as usize)
                    .copied()
                    .unwrap_or(-1);
                (aligned + 1).max(0) as usize
            } else {
                break;
            };
            if idx as isize == prev_idx {
                continue;
            }
            prev_idx = idx as isize;
            watch.step()?;
            perform_shift(self.words_h, start_h, length, idx, &mut self.cand);
            let prefix = common_prefix(self.words_h, &self.cand, start_h.min(idx));
            let dist = self.mat.distance_from(prefix, &self.cand, self.words_r)?;
            let key: Key = (
                self.pre_score - dist,
                length,
                -(start_h as isize),
                -(idx as isize),
            );
            self.checked += 1;
            if self.best_key.is_none_or(|best| key > best) {
                self.best_key = Some(key);
                self.best_words.clear();
                self.best_words.extend_from_slice(&self.cand);
            }
        }
        Ok(())
    }

    fn run(&mut self, watch: &mut Watch) -> Found<()> {
        let n_h = self.words_h.len();
        let n_r = self.words_r.len();
        for start_h in 0..n_h {
            let r_lo = start_h.saturating_sub(MAX_SHIFT_DIST);
            let r_hi = start_h.saturating_add(MAX_SHIFT_DIST + 1).min(n_r);
            for start_r in r_lo..r_hi {
                let mut length = 0usize;
                while length < MAX_SHIFT_SIZE
                    && start_h + length < n_h
                    && start_r + length < n_r
                    && self.words_h.get(start_h + length) == self.words_r.get(start_r + length)
                {
                    length += 1;
                    if !has_any_err(&self.alignment.hyp_err, start_h, length)
                        || !has_any_err(&self.alignment.ref_err, start_r, length)
                    {
                        continue;
                    }
                    let a = self.alignment.align.get(start_r).copied().unwrap_or(-1);
                    if (start_h as isize) <= a && a < (start_h + length) as isize {
                        continue;
                    }
                    self.try_span(start_h, start_r, length, watch)?;
                    if self.checked >= MAX_SHIFT_CANDIDATES {
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }
}

/// Finds the single best shift for the current hypothesis, matching `lib_ter._shift`.
pub fn best_shift(
    words_h: &[u32],
    words_r: &[u32],
    mat: &mut Matrix,
    pre_score: i64,
    alignment: &Alignment,
    checked_in: usize,
    watch: &mut Watch,
) -> Found<(i64, Vec<u32>, usize)> {
    let mut search = Search {
        words_h,
        words_r,
        alignment,
        mat,
        pre_score,
        cand: Vec::with_capacity(words_h.len()),
        best_key: None,
        best_words: Vec::new(),
        checked: checked_in,
    };
    search.run(watch)?;
    match search.best_key {
        Some((gain, _, _, _)) => Ok((gain, search.best_words, search.checked)),
        None => Ok((0, Vec::new(), search.checked)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifts_all_three_cases() {
        let w = [1, 2, 3, 4, 5];
        let mut out = Vec::new();
        perform_shift(&w, 3, 2, 1, &mut out);
        assert_eq!(out, [1, 4, 5, 2, 3]);
        perform_shift(&w, 0, 2, 4, &mut out);
        assert_eq!(out, [3, 4, 1, 2, 5]);
        perform_shift(&w, 1, 2, 2, &mut out);
        assert_eq!(out, [1, 4, 2, 3, 5]);
        perform_shift(&w, 3, 2, 4, &mut out);
        assert_eq!(out, [1, 2, 3, 4, 5]);
    }
}
