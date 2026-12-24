//! Makes a whole symbol in one call.

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};

use crate::bits::{Mode, Piece, encode, needed, size_class};
use crate::blank::{self, Grid};
use crate::{blocks, cells, masks, symbol};

/// The mode and the bytes of each piece of data.
type Pieces<'py> = Vec<(u8, Bound<'py, PyBytes>)>;

/// A finished symbol: the versions that were set on the way, the bytes if they are new, and the modules.
type Made<'py> = (Vec<usize>, Option<Vec<u16>>, Bound<'py, PyList>);

fn read_pieces<'py>(list: &Bound<'py, PyAny>, class: &Bound<'py, PyAny>) -> Option<Pieces<'py>> {
    let list = list.cast_exact::<PyList>().ok()?;
    let py = list.py();
    let (mode, data) = (pyo3::intern!(py, "mode"), pyo3::intern!(py, "data"));
    let (state, write) = (pyo3::intern!(py, "__dict__"), pyo3::intern!(py, "write"));
    list.iter()
        .map(|item| {
            if !item.get_type().is(class) || item.getattr(state).ok()?.contains(write).ok()? {
                return None;
            }
            let bytes = item.getattr(data).ok()?.cast_into_exact::<PyBytes>().ok()?;
            Some((item.getattr(mode).ok()?.extract().ok()?, bytes))
        })
        .collect()
}

fn as_pieces<'a>(pieces: &'a Pieces) -> Option<Vec<Piece<'a>>> {
    let pieces = pieces.iter().map(|(mode, data)| {
        Some(Piece {
            mode: Mode::new(*mode)?,
            data: data.as_bytes(),
        })
    });
    pieces
        .collect::<Option<Vec<_>>>()
        .filter(|pieces| pieces.iter().all(Piece::is_valid))
}

/// The versions that the library tries one after the other. The last one fits.
fn versions(pieces: &[Piece], level: usize, start: usize) -> Option<Vec<usize>> {
    let mut tried = Vec::new();
    let mut start = start;
    loop {
        let bits = needed(pieces, start);
        let next = (start..=40)
            .find(|version| blocks::capacity(*version, level).is_some_and(|room| room >= bits))?;
        tried.push(next);
        if size_class(next) == size_class(start) {
            return Some(tried);
        }
        start = next;
    }
}

fn fill(mut grid: Grid, version: usize, level: usize, mask: Option<usize>, data: &[u8]) -> Grid {
    symbol::write_info(&mut grid, level, 0);
    symbol::write_version(&mut grid, version);
    let free = symbol::free_cells(&grid);
    let mask = mask.unwrap_or_else(|| masks::best(&grid, &free, data, level));
    symbol::write_info(&mut grid, level, mask);
    symbol::write_data(&mut grid, &free, data, mask);
    grid
}

/// The blank symbol from the library's store, which it goes into the first time.
fn stored_blank(store: &Bound<'_, PyDict>, version: usize) -> PyResult<Option<Grid>> {
    if let Some(rows) = store.get_item(version)? {
        return Ok(cells::read(&rows).filter(|grid| grid.side == blank::side(version)));
    }
    let grid = blank::blank(version);
    store.set_item(version, cells::write(store.py(), &grid)?)?;
    Ok(Some(grid))
}

/// The versions that `best_fit` sets, or `None` if the original has to do it.
#[pyfunction]
pub fn fit(
    data: &Bound<'_, PyAny>,
    class: &Bound<'_, PyAny>,
    level: usize,
    start: usize,
) -> Option<Vec<usize>> {
    let pieces = read_pieces(data, class)?;
    versions(
        &as_pieces(&pieces)?,
        level,
        blocks::VERSIONS.contains(&start).then_some(start)?,
    )
}

/// What `make` sets, or `None` if the original has to do it.
#[pyfunction]
#[pyo3(signature = (data, class, level, version, mask, cache, store, is_fitted))]
#[expect(clippy::too_many_arguments, reason = "the state of a QRCode object")]
pub fn make<'py>(
    data: &Bound<'py, PyAny>,
    class: &Bound<'py, PyAny>,
    level: usize,
    version: Option<usize>,
    mask: Option<usize>,
    cache: Option<Vec<u8>>,
    store: &Bound<'py, PyDict>,
    is_fitted: bool,
) -> PyResult<Option<Made<'py>>> {
    let plan = || {
        let pieces = read_pieces(data, class)?;
        let pieces = as_pieces(&pieces)?;
        let start = version.unwrap_or(1);
        if !blocks::VERSIONS.contains(&start) || mask.is_some_and(|mask| mask > 7) || level > 3 {
            return None;
        }
        let tried = if is_fitted || version.is_none() {
            versions(&pieces, level, start)?
        } else {
            vec![start]
        };
        let last = *tried.last()?;
        let kept = cache.filter(|_| Some(last) == version);
        let is_new = kept.is_none();
        Some((
            tried,
            last,
            kept.or_else(|| encode(&pieces, last, level))?,
            is_new,
        ))
    };
    let Some((tried, last, bytes, is_new)) = plan() else {
        return Ok(None);
    };
    let Some(grid) = stored_blank(store, last)? else {
        return Ok(None);
    };
    let grid = fill(grid, last, level, mask, &bytes);
    if grid.cells.contains(&blank::Cell::Empty) {
        return Ok(None);
    }
    let modules = cells::write(data.py(), &grid)?;
    let bytes = is_new.then(|| bytes.into_iter().map(u16::from).collect());
    Ok(Some((tried, bytes, modules)))
}
