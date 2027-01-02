//! Beam Levenshtein edit distance and alignment traceback for TER.

use crate::stop::{Found, Stop, Watch};

/// Infinite cost matching `lib_ter._INT_INFINITY`.
pub const INF: i64 = 10_000_000_000_000_000;
const BEAM_WIDTH: usize = 25;
const MAX_CELLS: usize = 16_000_000;

/// Edit operations stored in the beam matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Op {
    Nop = 0,
    Sub = 1,
    Ins = 2,
    Del = 3,
    Undef = 4,
}

/// Alignment and error masks built from a flipped edit trace.
#[derive(Debug)]
pub struct Alignment {
    pub align: Vec<isize>,
    pub ref_err: Vec<u8>,
    pub hyp_err: Vec<u8>,
}

/// Reusable beam edit distance matrix for one `(n_h, n_r)` pair.
#[derive(Debug)]
pub struct Matrix {
    n_h: usize,
    n_r: usize,
    cols: usize,
    length_ratio: f64,
    beam_width: usize,
    costs: Vec<i64>,
    ops: Vec<Op>,
    buf_a: Vec<i64>,
    buf_b: Vec<i64>,
    dirty_a: (usize, usize),
    dirty_b: (usize, usize),
}

impl Matrix {
    /// Allocates a matrix for `n_h` hypothesis words and `n_r` reference words.
    pub fn new(n_h: usize, n_r: usize) -> Found<Self> {
        let rows = n_h.checked_add(1).ok_or(Stop::NotMine)?;
        let cols = n_r.checked_add(1).ok_or(Stop::NotMine)?;
        let cells = rows.checked_mul(cols).ok_or(Stop::NotMine)?;
        if cells > MAX_CELLS {
            return Err(Stop::NotMine);
        }
        let length_ratio = if n_h > 0 {
            n_r as f64 / n_h as f64
        } else {
            1.0
        };
        let half = length_ratio / 2.0;
        let beam_width = if (BEAM_WIDTH as f64) < half {
            (half + BEAM_WIDTH as f64).ceil() as usize
        } else {
            BEAM_WIDTH
        };
        let mut costs = vec![INF; cells];
        let mut ops = vec![Op::Undef; cells];
        for (j, (c, o)) in costs.iter_mut().zip(ops.iter_mut()).enumerate().take(cols) {
            *c = j as i64;
            *o = Op::Ins;
        }
        Ok(Self {
            n_h,
            n_r,
            cols,
            length_ratio,
            beam_width,
            costs,
            ops,
            buf_a: vec![INF; cols],
            buf_b: vec![INF; cols],
            dirty_a: (0, 0),
            dirty_b: (0, 0),
        })
    }

    fn row_bounds(&self, i: usize) -> (usize, usize) {
        let pseudo_diag = (i as f64 * self.length_ratio).floor() as usize;
        let min_j = pseudo_diag.saturating_sub(self.beam_width);
        let max_j = if i == self.n_h {
            self.cols
        } else {
            pseudo_diag.saturating_add(self.beam_width).min(self.cols)
        };
        (min_j, max_j)
    }

    /// Recomputes full rows (with ops) starting after `prefix` matching words.
    pub fn update_from(
        &mut self,
        prefix: usize,
        words_h: &[u32],
        words_r: &[u32],
        watch: &mut Watch,
    ) -> Found<i64> {
        for i in (prefix + 1)..=self.n_h {
            watch.step()?;
            let (min_j, max_j) = self.row_bounds(i);
            let h_word = words_h.get(i - 1).copied().unwrap_or(0);
            let (prev_row, cur_row) = ((i - 1) * self.cols, i * self.cols);
            for j in min_j..max_j {
                let (cost, op) = cell_op(&self.costs, prev_row, cur_row, j, h_word, words_r);
                if let Some(c) = self.costs.get_mut(cur_row + j) {
                    *c = cost;
                }
                if let Some(o) = self.ops.get_mut(cur_row + j) {
                    *o = op;
                }
            }
        }
        let last = self
            .costs
            .get(self.n_h * self.cols + self.n_r)
            .copied()
            .unwrap_or(INF);
        if last >= INF {
            Err(Stop::NotMine)
        } else {
            Ok(last)
        }
    }

    /// Computes only the edit distance for a candidate sharing `prefix` words with the matrix.
    pub fn distance_from(&mut self, prefix: usize, words_h: &[u32], words_r: &[u32]) -> Found<i64> {
        if prefix >= self.n_h {
            let last = self
                .costs
                .get(self.n_h * self.cols + self.n_r)
                .copied()
                .unwrap_or(INF);
            return if last >= INF {
                Err(Stop::NotMine)
            } else {
                Ok(last)
            };
        }
        clear_slice(&mut self.buf_a, self.dirty_a);
        let (lo, hi) = if prefix == 0 {
            (0, self.cols)
        } else {
            self.row_bounds(prefix)
        };
        let row_start = prefix * self.cols;
        if let (Some(dst), Some(src)) = (
            self.buf_a.get_mut(lo..hi),
            self.costs.get(row_start + lo..row_start + hi),
        ) {
            dst.copy_from_slice(src);
        }
        self.dirty_a = (lo, hi);
        for i in (prefix + 1)..=self.n_h {
            clear_slice(&mut self.buf_b, self.dirty_b);
            let (min_j, max_j) = self.row_bounds(i);
            let h_word = words_h.get(i - 1).copied().unwrap_or(0);
            step_row(&self.buf_a, &mut self.buf_b, min_j, max_j, h_word, words_r);
            self.dirty_b = (min_j, max_j);
            std::mem::swap(&mut self.buf_a, &mut self.buf_b);
            std::mem::swap(&mut self.dirty_a, &mut self.dirty_b);
        }
        let last = self.buf_a.get(self.n_r).copied().unwrap_or(INF);
        if last >= INF {
            Err(Stop::NotMine)
        } else {
            Ok(last)
        }
    }

    /// Walks back the optimal trace and builds the flipped alignment and error vectors.
    pub fn alignment(&self) -> Found<Alignment> {
        let mut trace = Vec::with_capacity(self.n_h + self.n_r);
        let (mut i, mut j) = (self.n_h, self.n_r);
        while i > 0 || j > 0 {
            let op = self
                .ops
                .get(i * self.cols + j)
                .copied()
                .unwrap_or(Op::Undef);
            match op {
                Op::Nop | Op::Sub => {
                    i = i.checked_sub(1).ok_or(Stop::NotMine)?;
                    j = j.checked_sub(1).ok_or(Stop::NotMine)?;
                }
                Op::Ins => j = j.checked_sub(1).ok_or(Stop::NotMine)?,
                Op::Del => i = i.checked_sub(1).ok_or(Stop::NotMine)?,
                Op::Undef => return Err(Stop::NotMine),
            }
            trace.push(op);
        }
        trace.reverse();
        build_alignment(&trace, self.n_h, self.n_r)
    }
}

fn cell_op(
    costs: &[i64],
    prev_row: usize,
    cur_row: usize,
    j: usize,
    h_word: u32,
    words_r: &[u32],
) -> (i64, Op) {
    if j == 0 {
        let prev_c = costs.get(prev_row).copied().unwrap_or(INF);
        return (prev_c.saturating_add(1), Op::Del);
    }
    let r_word = words_r.get(j - 1).copied().unwrap_or(0);
    let (sub_add, sub_op) = if h_word == r_word {
        (0, Op::Nop)
    } else {
        (1, Op::Sub)
    };
    let sub_c = costs
        .get(prev_row + j - 1)
        .copied()
        .unwrap_or(INF)
        .saturating_add(sub_add);
    let del_c = costs
        .get(prev_row + j)
        .copied()
        .unwrap_or(INF)
        .saturating_add(1);
    let ins_c = costs
        .get(cur_row + j - 1)
        .copied()
        .unwrap_or(INF)
        .saturating_add(1);
    let (mut best_c, mut best_op) = (INF, Op::Undef);
    if best_c > sub_c {
        best_c = sub_c;
        best_op = sub_op;
    }
    if best_c > del_c {
        best_c = del_c;
        best_op = Op::Del;
    }
    if best_c > ins_c {
        best_c = ins_c;
        best_op = Op::Ins;
    }
    (best_c, best_op)
}

fn step_row(
    prev: &[i64],
    cur: &mut [i64],
    min_j: usize,
    max_j: usize,
    h_word: u32,
    words_r: &[u32],
) {
    for j in min_j..max_j {
        let cost = if j == 0 {
            prev.first().copied().unwrap_or(INF).saturating_add(1)
        } else {
            let r_word = words_r.get(j - 1).copied().unwrap_or(0);
            let sub_add = i64::from(h_word != r_word);
            let sub_c = prev
                .get(j - 1)
                .copied()
                .unwrap_or(INF)
                .saturating_add(sub_add);
            let del_c = prev.get(j).copied().unwrap_or(INF).saturating_add(1);
            let ins_c = cur.get(j - 1).copied().unwrap_or(INF).saturating_add(1);
            INF.min(sub_c).min(del_c).min(ins_c)
        };
        if let Some(slot) = cur.get_mut(j) {
            *slot = cost;
        }
    }
}

fn clear_slice(buf: &mut [i64], range: (usize, usize)) {
    if let Some(slice) = buf.get_mut(range.0..range.1) {
        slice.fill(INF);
    }
}

fn build_alignment(inv_trace: &[Op], n_h: usize, n_r: usize) -> Found<Alignment> {
    let mut pos_hyp = -1isize;
    let mut hyp_err = Vec::with_capacity(n_h);
    let mut ref_err = Vec::with_capacity(n_r);
    let mut align = Vec::with_capacity(n_r);
    for &op in inv_trace {
        match op {
            Op::Nop => {
                pos_hyp += 1;
                align.push(pos_hyp);
                hyp_err.push(0);
                ref_err.push(0);
            }
            Op::Sub => {
                pos_hyp += 1;
                align.push(pos_hyp);
                hyp_err.push(1);
                ref_err.push(1);
            }
            Op::Del => {
                pos_hyp += 1;
                hyp_err.push(1);
            }
            Op::Ins => {
                align.push(pos_hyp);
                ref_err.push(1);
            }
            Op::Undef => return Err(Stop::NotMine),
        }
    }
    Ok(Alignment {
        align,
        ref_err,
        hyp_err,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_distance_and_alignment() {
        let mut watch = Watch::default();
        let (h, r) = ([1u32, 2, 3], [1u32, 4, 3]);
        let made = Matrix::new(h.len(), r.len());
        assert!(made.is_ok());
        if let Ok(mut mat) = made {
            assert_eq!(mat.update_from(0, &h, &r, &mut watch).ok(), Some(1));
            assert_eq!(mat.distance_from(1, &[1, 4, 3], &r).ok(), Some(0));
            assert!(mat.alignment().is_ok());
        }
    }
}
