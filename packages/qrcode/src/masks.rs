//! Finds the mask that makes a symbol easiest to read.

use crate::blank::{Cell, Grid};
use crate::lines::Line;
use crate::penalty::Plane;
use crate::symbol::{data_bits, info_cells};

/// Whether a mask changes the cell at a place.
pub fn is_masked(mask: usize, i: usize, j: usize) -> bool {
    let product = i * j;
    0 == match mask {
        0 => (i + j) % 2,
        1 => i % 2,
        2 => j % 3,
        3 => (i + j) % 3,
        4 => (i / 2 + j / 3) % 2,
        5 => product % 2 + product % 3,
        6 => (product % 2 + product % 3) % 2,
        _ => (product % 3 + (i + j) % 2) % 2,
    }
}

/// The best mask for the data in the free cells of a symbol.
pub fn best(grid: &Grid, free: &[(usize, usize)], data: &[u8], level: usize) -> usize {
    match grid.side {
        0..=64 => best_of::<1>(grid, free, data, level),
        65..=128 => best_of::<2>(grid, free, data, level),
        _ => best_of::<3>(grid, free, data, level),
    }
}

fn best_of<const N: usize>(
    grid: &Grid,
    free: &[(usize, usize)],
    data: &[u8],
    level: usize,
) -> usize {
    let mut plain = Plane::<N>::new(grid.side);
    let mut open = Plane::<N>::new(grid.side);
    for (row, line) in grid.rows().enumerate() {
        for (column, _) in line
            .iter()
            .enumerate()
            .filter(|(_, cell)| **cell == Cell::Dark)
        {
            plain.set(row, column, true);
        }
    }
    for (&(row, column), bit) in free.iter().zip(data_bits(data)) {
        plain.set(row, column, bit);
        open.set(row, column, true);
    }
    let lost = |mask: &usize| {
        let mut plane = masked(&plain, &open, *mask);
        info_cells(grid.side, level, *mask)
            .for_each(|(row, column, is_dark)| plane.set(row, column, is_dark));
        plane.lost_points()
    };
    (0..8).min_by_key(lost).unwrap_or(0)
}

fn masked<const N: usize>(plain: &Plane<N>, open: &Plane<N>, mask: usize) -> Plane<N> {
    let join = |lines: &[Line<N>], open: &[Line<N>], change: &dyn Fn(usize, usize) -> bool| {
        let changes: [Line<N>; 12] =
            std::array::from_fn(|i| Line::repeated(std::array::from_fn(|j| change(i, j))));
        let changes = changes.iter().cycle();
        lines
            .iter()
            .zip(open)
            .zip(changes)
            .map(|((line, open), change)| *line ^ *open & *change)
            .collect()
    };
    Plane {
        rows: join(&plain.rows, &open.rows, &|i, j| is_masked(mask, i, j)),
        columns: join(&plain.columns, &open.columns, &|j, i| is_masked(mask, i, j)),
    }
}
