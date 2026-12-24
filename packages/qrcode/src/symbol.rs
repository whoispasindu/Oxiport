//! Fills a symbol with data.

use crate::blank::{Cell, Grid};
use crate::masks::is_masked;

/// The remainder of a value after division by a generator with this many extra bits, joined to the value.
fn check_bits(value: u32, generator: u32, extra: u32) -> u32 {
    let mut rest = value << extra;
    while rest >> extra != 0 {
        rest ^= generator << (generator.leading_zeros() - rest.leading_zeros());
    }
    value << extra | rest
}

/// The cells that hold the error correction level and the mask, and whether they are dark.
pub fn info_cells(
    side: usize,
    level: usize,
    mask: usize,
) -> impl Iterator<Item = (usize, usize, bool)> {
    let bits = check_bits((level << 3 | mask) as u32, 0b101_0011_0111, 10) ^ 0b101_0100_0001_0010;
    let cells = (0..15).flat_map(move |i| {
        let is_dark = bits >> i & 1 == 1;
        let row = match i {
            0..6 => i,
            6..8 => i + 1,
            _ => side - 15 + i,
        };
        let column = match i {
            0..8 => side - 1 - i,
            8 => 7,
            _ => 14 - i,
        };
        [(row, 8, is_dark), (8, column, is_dark)]
    });
    cells.chain([(side - 8, 8, true)])
}

/// Write the error correction level and the mask.
pub fn write_info(grid: &mut Grid, level: usize, mask: usize) {
    info_cells(grid.side, level, mask)
        .for_each(|(row, column, is_dark)| grid.set(row, column, is_dark.into()));
}

/// Write the version, which larger symbols have.
pub fn write_version(grid: &mut Grid, version: usize) {
    if version < 7 {
        return;
    }
    let bits = check_bits(version as u32, 0b1_1111_0010_0101, 12);
    for i in 0..18 {
        let cell = (bits >> i & 1 == 1).into();
        let (near, far) = (i / 3, i % 3 + grid.side - 11);
        grid.set(near, far, cell);
        grid.set(far, near, cell);
    }
}

/// The empty cells in the order in which they get data.
pub fn free_cells(grid: &Grid) -> Vec<(usize, usize)> {
    let side = grid.side;
    let mut found = Vec::with_capacity(side * side);
    for (turn, right) in (1..side).rev().step_by(2).enumerate() {
        let right = if right <= 6 { right - 1 } else { right };
        for i in 0..side {
            let row = if turn % 2 == 0 { side - 1 - i } else { i };
            for column in [right, right.wrapping_sub(1)] {
                if grid.get(row, column) == Cell::Empty {
                    found.push((row, column));
                }
            }
        }
    }
    found
}

/// The bits of the data, followed by zeros without end.
pub fn data_bits(data: &[u8]) -> impl Iterator<Item = bool> {
    data.iter()
        .flat_map(|byte| (0..8).rev().map(move |i| byte >> i & 1 == 1))
        .chain(std::iter::repeat(false))
}

/// Write the data into the free cells, changed by a mask.
pub fn write_data(grid: &mut Grid, free: &[(usize, usize)], data: &[u8], mask: usize) {
    for (&(row, column), bit) in free.iter().zip(data_bits(data)) {
        grid.set(row, column, (bit != is_masked(mask, row, column)).into());
    }
}
