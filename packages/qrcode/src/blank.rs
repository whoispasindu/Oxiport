//! The parts that every symbol of a version has.

/// What is in one cell of a symbol.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Cell {
    #[default]
    Light,
    Dark,
    Empty,
}

impl From<bool> for Cell {
    fn from(is_dark: bool) -> Self {
        if is_dark { Self::Dark } else { Self::Light }
    }
}

/// A square of cells.
#[derive(Clone)]
pub struct Grid {
    pub side: usize,
    pub cells: Vec<Cell>,
}

impl Grid {
    /// The cell at a place, which is light outside the square.
    pub fn get(&self, row: usize, column: usize) -> Cell {
        if column >= self.side {
            return Cell::Light;
        }
        self.cells
            .get(row * self.side + column)
            .copied()
            .unwrap_or_default()
    }

    /// Change the cell at a place, if it is in the square.
    pub fn set(&mut self, row: usize, column: usize, cell: Cell) {
        if column < self.side
            && let Some(slot) = self.cells.get_mut(row * self.side + column)
        {
            *slot = cell;
        }
    }

    /// The rows from top to bottom.
    pub fn rows(&self) -> std::slice::ChunksExact<'_, Cell> {
        self.cells.chunks_exact(self.side.max(1))
    }
}

/// How many cells the sides of a version have.
pub fn side(version: usize) -> usize {
    version * 4 + 17
}

/// The patterns that scanners look for, with all other cells empty.
pub fn blank(version: usize) -> Grid {
    let side = side(version);
    let mut grid = Grid {
        side,
        cells: vec![Cell::Empty; side * side],
    };
    for (top, left) in [(0, 0), (side - 7, 0), (0, side - 7)] {
        finder(&mut grid, top, left);
    }
    alignment(&mut grid, version);
    for i in 8..side - 8 {
        for (row, column) in [(i, 6), (6, i)] {
            if grid.get(row, column) == Cell::Empty {
                grid.set(row, column, (i % 2 == 0).into());
            }
        }
    }
    grid
}

/// The cell of nested squares around a center, by its distance from it.
fn ring(row: usize, column: usize, center: usize) -> usize {
    row.abs_diff(center).max(column.abs_diff(center))
}

fn finder(grid: &mut Grid, top: usize, left: usize) {
    for row in 0..9 {
        for column in 0..9 {
            if let (Some(y), Some(x)) = ((top + row).checked_sub(1), (left + column).checked_sub(1))
            {
                let is_dark = !matches!(ring(row, column, 4), 2 | 4);
                grid.set(y, x, is_dark.into());
            }
        }
    }
}

fn alignment(grid: &mut Grid, version: usize) {
    let centers = centers(version);
    for &row in &centers {
        for &column in &centers {
            if grid.get(row, column) != Cell::Empty {
                continue;
            }
            for i in 0..5 {
                for j in 0..5 {
                    grid.set(row + i - 2, column + j - 2, (ring(i, j, 2) != 1).into());
                }
            }
        }
    }
}

/// The rows and columns of the small squares.
fn centers(version: usize) -> Vec<usize> {
    if version == 1 {
        return Vec::new();
    }
    let count = version / 7 + 2;
    let last = version * 4 + 10;
    let step = if version == 32 {
        26
    } else {
        (version * 4 + count * 2 + 1) / (count * 2 - 2) * 2
    };
    let mut centers: Vec<usize> = (0..count - 1).map(|i| last - i * step).collect();
    centers.push(6);
    centers.reverse();
    centers
}

#[cfg(test)]
mod tests {
    use super::centers;

    #[test]
    fn centers_match_the_standard() {
        assert!(centers(1).is_empty());
        assert_eq!(centers(2), [6, 18]);
        assert_eq!(centers(7), [6, 22, 38]);
        assert_eq!(centers(15), [6, 26, 48, 70]);
        assert_eq!(centers(32), [6, 34, 60, 86, 112, 138]);
        assert_eq!(centers(40), [6, 30, 58, 86, 114, 142, 170]);
    }
}
