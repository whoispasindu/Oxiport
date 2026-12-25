//! All cells of a sheet.

use std::collections::HashMap;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::cell::{Cell, Cells};

/// In rows with so many cells it is quick to look at each.
const SHORT: usize = 16;

/// A cell in a row.
#[derive(Debug)]
pub struct Slot {
    pub column: i64,
    /// The number of the format, or 0.
    pub format: usize,
    pub cell: Cell,
}

/// A row with cells. They are in the order in which the program wrote them.
#[derive(Debug)]
pub struct Row {
    pub number: i64,
    pub cells: Vec<Slot>,
    /// Whether they are also in the order of their columns.
    is_sorted: bool,
    /// Where the cells of a long row are if they are not in the order of their columns.
    places: HashMap<i64, usize>,
}

impl Row {
    pub fn new(number: i64) -> Self {
        Self {
            number,
            cells: Vec::new(),
            is_sorted: true,
            places: HashMap::new(),
        }
    }

    /// The cells between two columns, in the order of their columns.
    pub fn between(&self, (first, last): (i64, i64)) -> Vec<&Slot> {
        if self.is_sorted {
            let start = self.cells.partition_point(|slot| slot.column < first);
            let rest = self.cells.iter().skip(start);
            return rest.take_while(|slot| slot.column <= last).collect();
        }
        let cells = self.cells.iter();
        let mut cells: Vec<_> = cells
            .filter(|slot| (first..=last).contains(&slot.column))
            .collect();
        cells.sort_by_key(|slot| slot.column);
        cells
    }

    /// The first and last column with a cell between two columns.
    pub fn ends(&self, (first, last): (i64, i64)) -> Option<(i64, i64)> {
        let columns = self.cells.iter().map(|slot| slot.column);
        let mut columns = columns.filter(|column| (first..=last).contains(column));
        let start = columns.next()?;
        Some(columns.fold((start, start), |(first, last), column| {
            (first.min(column), last.max(column))
        }))
    }

    fn place(&self, column: i64) -> Option<usize> {
        if self.is_sorted {
            return self
                .cells
                .binary_search_by_key(&column, |slot| slot.column)
                .ok();
        }
        if self.places.is_empty() {
            return self.cells.iter().position(|slot| slot.column == column);
        }
        self.places.get(&column).copied()
    }

    fn set(&mut self, slot: Slot) {
        let is_last = self
            .cells
            .last()
            .is_none_or(|last| last.column < slot.column);
        if self.is_sorted && is_last {
            self.cells.push(slot);
            return;
        }
        let known = self.place(slot.column);
        if let Some(known) = known.and_then(|place| self.cells.get_mut(place)) {
            *known = slot;
            return;
        }
        self.is_sorted = false;
        if !self.places.is_empty() {
            self.places.insert(slot.column, self.cells.len());
        }
        self.cells.push(slot);
        if self.places.is_empty() && self.cells.len() > SHORT {
            let places = self.cells.iter().enumerate();
            self.places = places.map(|(place, slot)| (slot.column, place)).collect();
        }
    }
}

/// The cells of a sheet, until Python wants to see them.
#[pyclass(module = "oxiport_xlsxwriter._core")]
#[derive(Debug, Default)]
pub struct Table {
    pub rows: Vec<Row>,
    /// Where the rows are in the list.
    places: HashMap<i64, usize>,
    /// The formats, each once. The first one has the number 1.
    pub formats: Vec<Py<PyAny>>,
    numbers: HashMap<usize, usize>,
    /// The format that was used last, and its number.
    last: (usize, usize),
}

impl Table {
    /// The number of a format.
    pub fn format(&mut self, format: Option<&Bound<'_, PyAny>>) -> usize {
        let Some(format) = format else {
            return 0;
        };
        let address = format.as_ptr().addr();
        if self.last.0 != address {
            let formats = &mut self.formats;
            let number = *self.numbers.entry(address).or_insert_with(|| {
                formats.push(format.clone().unbind());
                formats.len()
            });
            self.last = (address, number);
        }
        self.last.1
    }

    pub fn set(&mut self, row: i64, slot: Slot) {
        if let Some(last) = self.rows.last_mut().filter(|last| last.number == row) {
            last.set(slot);
            return;
        }
        let rows = &mut self.rows;
        let place = *self.places.entry(row).or_insert_with(|| {
            rows.push(Row::new(row));
            rows.len() - 1
        });
        if let Some(row) = rows.get_mut(place) {
            row.set(slot);
        }
    }

    /// Makes sure that all rows between two numbers are there.
    pub fn add_rows(&mut self, first: i64, last: i64) {
        for number in first..=last {
            let rows = &mut self.rows;
            self.places.entry(number).or_insert_with(|| {
                rows.push(Row::new(number));
                rows.len() - 1
            });
        }
    }

    pub fn row(&self, number: i64) -> Option<&Row> {
        self.rows.get(*self.places.get(&number)?)
    }

    /// The rows between two numbers.
    pub fn between(&self, first: i64, last: i64) -> Vec<&Row> {
        let count = last.saturating_sub(first);
        if usize::try_from(count).is_ok_and(|count| count < self.rows.len()) {
            let places = (first..=last).filter_map(|number| self.places.get(&number));
            return places.filter_map(|place| self.rows.get(*place)).collect();
        }
        let rows = self.rows.iter();
        rows.filter(|row| (first..=last).contains(&row.number))
            .collect()
    }

    /// Forgets the cells.
    pub fn clear(&mut self) {
        self.rows.clear();
        self.places.clear();
    }

    /// Puts rows into a dictionary, with the cells between two columns or all cells.
    pub fn fill(
        &self,
        rows: &[&Row],
        columns: Option<(i64, i64)>,
        table: &Bound<'_, PyAny>,
        cells: &Cells,
    ) -> PyResult<()> {
        let py = table.py();
        for row in rows {
            let known = PyDict::new(py);
            table.set_item(row.number, &known)?;
            let slots =
                columns.map_or_else(|| row.cells.iter().collect(), |ends| row.between(ends));
            for slot in slots {
                let format = self.formats.get(slot.format.wrapping_sub(1));
                known.set_item(slot.column, cells.make(py, &slot.cell, format)?)?;
            }
        }
        Ok(())
    }

    /// Reads such a dictionary. Gives nothing if a row or column is not a whole number.
    pub fn read(table: &Bound<'_, PyDict>, cells: &Cells) -> Option<Self> {
        let mut new = Self::default();
        for (row, columns) in table {
            let row = row.extract().ok()?;
            for (column, cell) in columns.cast_exact::<PyDict>().ok()? {
                let column = column.extract().ok()?;
                let (cell, format) = cells.read(&cell);
                let format = new.format(format.as_ref());
                new.set(
                    row,
                    Slot {
                        column,
                        format,
                        cell,
                    },
                );
            }
        }
        Some(new)
    }
}

#[pymethods]
impl Table {
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        for slot in self.rows.iter().flat_map(|row| &row.cells) {
            match &slot.cell {
                Cell::Number(object) | Cell::Text(object) | Cell::Object(object) => {
                    visit.call(object)?
                }
                Cell::Formula(formula) => visit.call(&formula.1)?,
                _ => (),
            }
        }
        self.formats
            .iter()
            .try_for_each(|format| visit.call(format))
    }

    fn __clear__(&mut self) {
        self.clear();
        self.formats.clear();
        self.numbers.clear();
        self.last = (0, 0);
    }
}
