//! Symbols made of block characters.

use pyo3::prelude::*;

use crate::blank::Cell;
use crate::cells;

/// The widest border that is drawn here.
const WIDEST: usize = 1000;

/// What `get_ascii` returns, or `None` if the original has to do it.
#[pyfunction]
pub fn draw_text(
    modules: &Bound<'_, PyAny>,
    count: usize,
    border: usize,
    tty: bool,
    invert: bool,
) -> Option<String> {
    let grid = cells::read_full(modules).filter(|grid| grid.side == count && border <= WIDEST)?;
    let invert = invert || tty;
    let end = count + 2 * border;
    let codes = if invert {
        ['█', '▄', '▀', '\u{a0}']
    } else {
        ['\u{a0}', '▀', '▄', '█']
    };
    let cell = |row: usize, column: usize| {
        if invert && border > 0 && row.max(column) >= end {
            return 1;
        }
        match (row.checked_sub(border), column.checked_sub(border)) {
            (Some(row), Some(column)) => usize::from(grid.get(row, column) == Cell::Dark),
            _ => 0,
        }
    };
    let mut text = String::with_capacity((end * 3 + 24) * (end / 2 + 1));
    for row in (0..end).step_by(2) {
        if tty {
            text.push_str(if row + 1 < end {
                "\x1b[48;5;232m\x1b[38;5;255m"
            } else {
                "\x1b[38;5;255m"
            });
        }
        for column in 0..end {
            text.extend(codes.get(cell(row, column) + 2 * cell(row + 1, column)));
        }
        text.push_str(if tty { "\x1b[0m\n" } else { "\n" });
    }
    Some(text)
}
