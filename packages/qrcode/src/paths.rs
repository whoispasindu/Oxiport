//! SVG paths.

use pyo3::prelude::*;

use crate::blank::Cell;
use crate::canvas::is_eye;
use crate::cells;

/// The three pieces of a path that depend on the column or on the row, for each of them.
type Pieces = Vec<[String; 3]>;

/// The path of each dark cell, or `None` if the original has to do it.
#[pyfunction]
pub fn subpaths(
    modules: &Bound<'_, PyAny>,
    body: (Pieces, Pieces),
    eyes: (Pieces, Pieces),
) -> Option<Vec<String>> {
    let grid = cells::read_full(modules)?;
    if body.0.len() != grid.side || eyes.0.len() != grid.side {
        return None;
    }
    let mut paths = Vec::new();
    for (i, line) in grid.rows().enumerate() {
        for (j, _) in line
            .iter()
            .enumerate()
            .filter(|(_, cell)| **cell == Cell::Dark)
        {
            let (columns, rows) = if is_eye(grid.side, i, j) {
                &eyes
            } else {
                &body
            };
            let pieces = columns.get(j)?.iter().zip(rows.get(i)?);
            paths.push(
                pieces
                    .flat_map(|(across, down)| [across.as_str(), down.as_str()])
                    .collect(),
            );
        }
    }
    Some(paths)
}
