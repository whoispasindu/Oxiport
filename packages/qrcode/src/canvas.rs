//! Draws symbols into the pixels of an image.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::blank::{Cell, Grid};
use crate::cells;

/// Rectangles have to end before this place, on both sides of zero.
const FARTHEST: f64 = 1e9;

/// A piece of a drawn cell: its place in the cell, its width, how it looks normally, how it looks when none of some
/// neighbors is dark, and which neighbors those are.
type Part<'py> = (i64, i64, i64, Bound<'py, PyBytes>, Bound<'py, PyBytes>, u16);

/// How a drawer draws a dark cell.
#[derive(FromPyObject)]
pub enum Look<'py> {
    /// A rectangle in one color, smaller than the cell by a margin.
    Rectangle((Bound<'py, PyBytes>, f64)),
    /// Small pictures.
    Pictures(Vec<Part<'py>>),
}

struct Canvas {
    pixels: Vec<u8>,
    width: i64,
    height: i64,
    bands: i64,
}

impl Canvas {
    /// The bytes of one row between two columns, both inside the image.
    fn span(&mut self, y: i64, from: i64, to: i64) -> Option<&mut [u8]> {
        let start = (y * self.width + from) * self.bands;
        let end = start + (to - from) * self.bands;
        self.pixels
            .get_mut(usize::try_from(start).ok()?..usize::try_from(end).ok()?)
    }

    fn paste(&mut self, x: i64, y: i64, width: i64, picture: &[u8]) -> Option<()> {
        let row_bytes = usize::try_from(width.checked_mul(self.bands)?)
            .ok()
            .filter(|size| *size > 0)?;
        let (from, to) = (x.max(0), x.checked_add(width)?.min(self.width));
        if from >= to {
            return Some(());
        }
        let skipped = usize::try_from((from - x) * self.bands).ok()?;
        for (i, row) in (y..).zip(picture.chunks_exact(row_bytes)) {
            if (0..self.height).contains(&i) {
                let target = self.span(i, from, to)?;
                target.copy_from_slice(row.get(skipped..skipped + target.len())?);
            }
        }
        Some(())
    }

    fn fill(&mut self, edges: [f64; 4], color: &[u8]) -> Option<()> {
        let [left, top, right, bottom] = edges;
        let is_near = edges.iter().all(|edge| edge.abs() < FARTHEST);
        if !is_near
            || left > right
            || top > bottom
            || color.len() != usize::try_from(self.bands).ok()?
        {
            return None;
        }
        let [left, top, right, bottom] = edges.map(|edge| edge as i64);
        let (from, to) = (left.max(0), (right + 1).min(self.width));
        for y in top.max(0)..(bottom + 1).min(self.height) {
            if from < to {
                self.span(y, from, to)?
                    .chunks_exact_mut(color.len())
                    .for_each(|pixel| pixel.copy_from_slice(color));
            }
        }
        Some(())
    }

    fn draw(&mut self, look: &Look, x: i64, y: i64, size: i64, neighbors: u16) -> Option<()> {
        match look {
            Look::Rectangle((color, margin)) => {
                let (near, far) = (
                    |edge: i64| edge as f64 + margin,
                    |edge: i64| (edge + size - 1) as f64 - margin,
                );
                self.fill([near(x), near(y), far(x), far(y)], color.as_bytes())
            }
            Look::Pictures(parts) => {
                parts
                    .iter()
                    .try_for_each(|(right, down, width, plain, round, needed)| {
                        let picture = if neighbors & needed == 0 {
                            round
                        } else {
                            plain
                        };
                        self.paste(
                            x.checked_add(*right)?,
                            y.checked_add(*down)?,
                            *width,
                            picture.as_bytes(),
                        )
                    })
            }
        }
    }
}

/// The dark cells around a cell, from the top left one in the lowest bit to the bottom right one.
fn neighbors(grid: &Grid, row: usize, column: usize) -> u16 {
    let around = (0..3).flat_map(|i| (0..3).map(move |j| (row + i, column + j)));
    around.enumerate().fold(0, |bits, (index, (i, j))| {
        match (i.checked_sub(1), j.checked_sub(1)) {
            (Some(i), Some(j)) => bits | u16::from(grid.get(i, j) == Cell::Dark) << index,
            _ => bits,
        }
    })
}

/// Whether a cell is in one of the three large squares.
pub fn is_eye(side: usize, row: usize, column: usize) -> bool {
    (row < 7 && (column < 7 || side - column < 8)) || (side - row < 8 && column < 7)
}

/// The pixels of an image with all dark cells drawn, or `None` if the original has to do it.
#[pyfunction]
pub fn stamp<'py>(
    modules: &Bound<'py, PyAny>,
    pixels: &Bound<'py, PyBytes>,
    bands: i64,
    border: i64,
    size: i64,
    body: Look<'py>,
    eyes: Look<'py>,
) -> Option<Bound<'py, PyBytes>> {
    if bands < 1 || border < 0 || size < 1 {
        return None;
    }
    let grid = cells::read_full(modules)?;
    let side = i64::try_from(grid.side)
        .ok()?
        .checked_add(border.checked_mul(2)?)?
        .checked_mul(size)?;
    if side.checked_mul(side)?.checked_mul(bands)? != i64::try_from(pixels.as_bytes().len()).ok()? {
        return None;
    }
    let mut canvas = Canvas {
        pixels: pixels.as_bytes().to_vec(),
        width: side,
        height: side,
        bands,
    };
    for (row, line) in grid.rows().enumerate() {
        for (column, _) in line
            .iter()
            .enumerate()
            .filter(|(_, cell)| **cell == Cell::Dark)
        {
            let look = if is_eye(grid.side, row, column) {
                &eyes
            } else {
                &body
            };
            let x = (i64::try_from(column).ok()? + border) * size;
            let y = (i64::try_from(row).ok()? + border) * size;
            canvas.draw(look, x, y, size, neighbors(&grid, row, column))?;
        }
    }
    Some(PyBytes::new(modules.py(), &canvas.pixels))
}

/// A picture with one bit for each pixel, set where cells are dark, or `None` if the original has to do it. The symbol
/// must have `count` rows, and the picture must become `width` pixels wide.
#[pyfunction]
pub fn coverage<'py>(
    modules: &Bound<'py, PyAny>,
    count: usize,
    border: usize,
    size: usize,
    width: usize,
) -> Option<Bound<'py, PyBytes>> {
    let grid = cells::read_full(modules).filter(|grid| grid.side == count)?;
    let side = grid
        .side
        .checked_add(border.checked_mul(2)?)?
        .checked_mul(size)?;
    if side != width {
        return None;
    }
    let row_bytes = side.div_ceil(8);
    let picture_bytes = row_bytes.checked_mul(side)?;
    let mut picture = Vec::new();
    picture.try_reserve_exact(picture_bytes).ok()?;
    picture.resize(row_bytes * border * size, 0);
    for line in grid.rows() {
        let mut row = vec![0u8; row_bytes];
        for (column, _) in line
            .iter()
            .enumerate()
            .filter(|(_, cell)| **cell == Cell::Dark)
        {
            let left = (column + border) * size;
            for x in left..left + size {
                if let Some(byte) = row.get_mut(x / 8) {
                    *byte |= 0x80 >> (x % 8);
                }
            }
        }
        (0..size).for_each(|_| picture.extend(&row));
    }
    picture.resize(picture_bytes, 0);
    Some(PyBytes::new(modules.py(), &picture))
}
