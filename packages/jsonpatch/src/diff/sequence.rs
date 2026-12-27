//! Exact port of Python's `difflib.SequenceMatcher(None, a, b, autojunk)`.

use std::collections::HashMap;
use std::hash::Hash;

use crate::stop::{Found, Watch};

/// A differing slice `(i1, i2, j1, j2)` between two sequences.
pub type Run = (usize, usize, usize, usize);

/// The same items `(i, j, size)` in both sequences.
type Block = (usize, usize, usize);

/// Where the second sequence has each item of the first one.
struct Places {
    /// For each item of the first sequence the number of its positions.
    numbers: Vec<Option<usize>>,
    positions: Vec<Vec<usize>>,
}

impl Places {
    fn new<T: Copy + Eq + Hash>(a: &[T], b: &[T], autojunk: bool) -> Self {
        let mut known: HashMap<T, usize> = HashMap::new();
        let mut positions: Vec<Vec<usize>> = Vec::new();
        for (j, &item) in b.iter().enumerate() {
            let number = *known.entry(item).or_insert(positions.len());
            match positions.get_mut(number) {
                Some(places) => places.push(j),
                None => positions.push(vec![j]),
            }
        }
        if autojunk && b.len() >= 200 {
            let limit = b.len() / 100 + 1;
            let popular = |places: &&mut Vec<usize>| places.len() > limit;
            positions.iter_mut().filter(popular).for_each(Vec::clear);
        }
        let numbers = a.iter().map(|item| known.get(item).copied()).collect();
        Self { numbers, positions }
    }

    /// The positions of the item at `i` that are within `blo..bhi`.
    fn of(&self, i: usize, blo: usize, bhi: usize) -> &[usize] {
        let number = self.numbers.get(i).copied().flatten();
        let Some(all) = number.and_then(|number| self.positions.get(number)) else {
            return &[];
        };
        let start = all.partition_point(|&j| j < blo);
        let end = all.partition_point(|&j| j < bhi);
        all.get(start..end).unwrap_or_default()
    }
}

/// How long the match is that ends at each position of the second sequence, for one item of the first.
/// Position `j` is at `j + 1`.
struct Lengths {
    before: Vec<usize>,
    now: Vec<usize>,
}

impl Lengths {
    fn new(size: usize) -> Self {
        Self {
            before: vec![0; size + 1],
            now: vec![0; size + 1],
        }
    }

    /// Goes to the next item. `old` has the positions that `before` was filled for.
    fn next(&mut self, old: &[usize]) {
        for &j in old {
            if let Some(slot) = self.before.get_mut(j + 1) {
                *slot = 0;
            }
        }
        std::mem::swap(&mut self.before, &mut self.now);
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
}

fn find_longest_match<T: Eq>(
    a: &[T],
    b: &[T],
    places: &Places,
    lengths: &mut Lengths,
    bounds: Bounds,
    watch: &mut Watch,
) -> Found<Block> {
    let Bounds { alo, ahi, blo, bhi } = bounds;
    let (mut best, mut last): (Block, &[usize]) = ((alo, blo, 0), &[]);
    for i in alo..ahi {
        watch.step()?;
        let here = places.of(i, blo, bhi);
        for &j in here {
            watch.step()?;
            let size = lengths.before.get(j).copied().unwrap_or(0) + 1;
            if let Some(slot) = lengths.now.get_mut(j + 1) {
                *slot = size;
            }
            if size > best.2 {
                best = (i + 1 - size, j + 1 - size, size);
            }
        }
        lengths.next(last);
        last = here;
    }
    lengths.next(last);
    Ok(extend_match(a, b, bounds, best))
}

fn extend_match<T: Eq>(
    a: &[T],
    b: &[T],
    bounds: Bounds,
    (mut besti, mut bestj, mut bestsize): Block,
) -> Block {
    while besti > bounds.alo && bestj > bounds.blo && a.get(besti - 1) == b.get(bestj - 1) {
        besti -= 1;
        bestj -= 1;
        bestsize += 1;
    }
    while besti + bestsize < bounds.ahi
        && bestj + bestsize < bounds.bhi
        && a.get(besti + bestsize) == b.get(bestj + bestsize)
    {
        bestsize += 1;
    }
    (besti, bestj, bestsize)
}

fn collapse_blocks(mut blocks: Vec<Block>, la: usize, lb: usize) -> Vec<Block> {
    blocks.sort_unstable();
    let (mut i1, mut j1, mut k1) = (0, 0, 0);
    let mut non_adjacent = Vec::with_capacity(blocks.len() + 1);
    for (i2, j2, k2) in blocks {
        if i1 + k1 == i2 && j1 + k1 == j2 {
            k1 += k2;
        } else {
            if k1 > 0 {
                non_adjacent.push((i1, j1, k1));
            }
            (i1, j1, k1) = (i2, j2, k2);
        }
    }
    if k1 > 0 {
        non_adjacent.push((i1, j1, k1));
    }
    non_adjacent.push((la, lb, 0));
    non_adjacent
}

fn matching_blocks<T: Copy + Eq + Hash>(
    a: &[T],
    b: &[T],
    autojunk: bool,
    watch: &mut Watch,
) -> Found<Vec<Block>> {
    let places = Places::new(a, b, autojunk);
    let mut lengths = Lengths::new(b.len());
    let mut queue = vec![Bounds {
        alo: 0,
        ahi: a.len(),
        blo: 0,
        bhi: b.len(),
    }];
    let mut blocks = Vec::new();
    while let Some(bounds) = queue.pop() {
        let (i, j, k) = find_longest_match(a, b, &places, &mut lengths, bounds, watch)?;
        if k > 0 {
            blocks.push((i, j, k));
            if bounds.alo < i && bounds.blo < j {
                queue.push(Bounds {
                    alo: bounds.alo,
                    ahi: i,
                    blo: bounds.blo,
                    bhi: j,
                });
            }
            if i + k < bounds.ahi && j + k < bounds.bhi {
                queue.push(Bounds {
                    alo: i + k,
                    ahi: bounds.ahi,
                    blo: j + k,
                    bhi: bounds.bhi,
                });
            }
        }
    }
    Ok(collapse_blocks(blocks, a.len(), b.len()))
}

/// Returns all non-equal opcode ranges `(i1, i2, j1, j2)` from `SequenceMatcher.get_opcodes()`.
pub fn diff_runs<T: Copy + Eq + Hash>(
    a: &[T],
    b: &[T],
    autojunk: bool,
    watch: &mut Watch,
) -> Found<Vec<Run>> {
    let blocks = matching_blocks(a, b, autojunk, watch)?;
    let mut runs = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (ai, bj, size) in blocks {
        if i < ai || j < bj {
            runs.push((i, ai, j, bj));
        }
        i = ai + size;
        j = bj + size;
    }
    Ok(runs)
}
