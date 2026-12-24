//! Symbols as lists of lists of `True`, `False` and `None`.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PyNone};

use crate::blank::{Cell, Grid};

/// The most rows that are read here. The largest symbol has 177.
const MOST_ROWS: usize = 1000;

/// The objects that lists of cells hold.
struct Values<'py> {
    light: Bound<'py, PyAny>,
    dark: Bound<'py, PyAny>,
    empty: Bound<'py, PyAny>,
}

impl<'py> Values<'py> {
    fn new(py: Python<'py>) -> Self {
        Self {
            light: PyBool::new(py, false).to_owned().into_any(),
            dark: PyBool::new(py, true).to_owned().into_any(),
            empty: PyNone::get(py).to_owned().into_any(),
        }
    }

    fn read(&self, item: &Bound<'py, PyAny>) -> Option<Cell> {
        if item.is(&self.light) {
            Some(Cell::Light)
        } else if item.is(&self.dark) {
            Some(Cell::Dark)
        } else if item.is(&self.empty) {
            Some(Cell::Empty)
        } else {
            None
        }
    }

    fn write(&self, cell: Cell) -> &Bound<'py, PyAny> {
        match cell {
            Cell::Light => &self.light,
            Cell::Dark => &self.dark,
            Cell::Empty => &self.empty,
        }
    }
}

/// Read a square list of lists. Anything else gives `None`.
pub fn read(rows: &Bound<'_, PyAny>) -> Option<Grid> {
    let rows = rows.cast_exact::<PyList>().ok()?;
    let values = Values::new(rows.py());
    let side = rows.len();
    if side > MOST_ROWS {
        return None;
    }
    let mut cells = Vec::with_capacity(side * side);
    for row in rows {
        let row = row.cast_into_exact::<PyList>().ok()?;
        if row.len() != side {
            return None;
        }
        for item in row {
            cells.push(values.read(&item)?);
        }
    }
    (cells.len() == side * side).then_some(Grid { side, cells })
}

/// Read a square list of lists that has no empty cells.
pub fn read_full(rows: &Bound<'_, PyAny>) -> Option<Grid> {
    read(rows).filter(|grid| !grid.cells.contains(&Cell::Empty))
}

/// Make new lists from a symbol.
pub fn write<'py>(py: Python<'py>, grid: &Grid) -> PyResult<Bound<'py, PyList>> {
    let values = Values::new(py);
    let rows = PyList::empty(py);
    for row in grid.rows() {
        rows.append(PyList::new(py, row.iter().map(|cell| values.write(*cell)))?)?;
    }
    Ok(rows)
}
