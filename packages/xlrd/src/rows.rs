//! Buffer one new row at a time. Earlier rows stay in the Python lists.

use crate::guard::Guard;
use crate::records::{Batch, field, short};
use crate::sheet::{attribute, integer};
use crate::stop::{Found, Stop, Watch};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString};

/// The sheet's lists and one pending row.
pub struct Rows<'py> {
    array: Bound<'py, PyAny>,
    empty: Bound<'py, PyAny>,
    values: Bound<'py, PyList>,
    types: Bound<'py, PyList>,
    formats: Bound<'py, PyList>,
    rich: Bound<'py, PyDict>,
    ragged: bool,
    formatting: bool,
    first: i32,
    width: usize,
    row: Vec<Bound<'py, PyAny>>,
    kinds: Vec<u8>,
    indexes: Vec<u8>,
}

impl<'py> Rows<'py> {
    pub fn new(
        guard: &Guard,
        sheet: &Bound<'py, PyAny>,
        ragged: bool,
        formatting: bool,
    ) -> Found<Self> {
        let py = sheet.py();
        let height = integer(sheet, "nrows")?;
        let width = integer(sheet, "ncols")?;
        let values: Bound<'_, PyList> = attribute(sheet, "_cell_values")?;
        let types: Bound<'_, PyList> = attribute(sheet, "_cell_types")?;
        let formats: Bound<'_, PyList> = attribute(sheet, "_cell_xf_indexes")?;
        if width > 256
            || height != values.len()
            || height != types.len()
            || values.is(&types)
            || formats.is(&values)
            || formats.is(&types)
            || formats.len() != if formatting { height } else { 0 }
        {
            return Err(Stop::NotMine);
        }
        Self::check_seeds(guard, sheet)?;
        Ok(Self {
            array: guard.array.bind(py).clone(),
            empty: PyString::new(py, "").into_any(),
            values,
            types,
            formats,
            ragged,
            formatting,
            rich: attribute(sheet, "rich_text_runlist_map")?,
            first: attribute::<pyo3::types::PyInt>(sheet, "_first_full_rowx")?
                .extract::<i32>()
                .map_err(|_| Stop::NotMine)?,
            width,
            row: Vec::new(),
            kinds: Vec::new(),
            indexes: Vec::new(),
        })
    }

    fn check_seeds(guard: &Guard, sheet: &Bound<'_, PyAny>) -> Found<()> {
        for (name, code, value) in [("bt", "B", 0), ("bf", "h", -1)] {
            let seed = sheet.getattr(name).map_err(|_| Stop::NotMine)?;
            if !seed.get_type().is(&guard.array)
                || seed.len()? != 1
                || !seed.getattr("typecode")?.eq(code)?
                || !seed.get_item(0)?.eq(value)?
            {
                return Err(Stop::NotMine);
            }
        }
        Ok(())
    }

    fn flush(&mut self) -> PyResult<()> {
        let py = self.values.py();
        let width = if self.ragged {
            self.row.len()
        } else {
            self.width
        };
        self.row.resize(width, self.empty.clone());
        self.kinds.resize(width, 0);
        self.types
            .append(self.array.call1(("B", PyBytes::new(py, &self.kinds)))?)?;
        self.values.append(PyList::new(py, self.row.drain(..))?)?;
        self.kinds.clear();
        if self.formatting {
            self.indexes.resize(width.saturating_mul(2), 255);
            self.formats
                .append(self.array.call1(("h", PyBytes::new(py, &self.indexes)))?)?;
            self.indexes.clear();
        }
        Ok(())
    }

    fn widen(&mut self, row: usize, width: usize) {
        if width > self.width {
            self.width = width;
            if !self.ragged && self.first > -2 {
                self.first = row as i32;
            }
        }
    }

    /// Only start new rows. Leave writes to already published rows to put_cell.
    pub fn put(&mut self, batch: &mut Batch<'py>, watch: &mut Watch) -> Found<()> {
        let row = batch.row;
        if row < self.values.len()
            || row.saturating_sub(self.values.len()) > 1024
            || batch.col < self.row.len() && row == self.values.len()
        {
            return Err(Stop::NotMine);
        }
        if row > self.values.len() && !self.row.is_empty() {
            self.flush()?;
        }
        self.widen(row, batch.col.saturating_add(1));
        while self.values.len() < row {
            watch.step()?;
            self.flush()?;
        }
        if let Some(runs) = batch.runs.take() {
            self.rich.set_item((row, batch.col), runs)?;
        }
        self.row.resize(batch.col, self.empty.clone());
        self.kinds.resize(batch.col, 0);
        if self.formatting {
            self.indexes.resize(batch.col.saturating_mul(2), 255);
        }
        for cell in batch.cells.drain(..) {
            self.row.push(cell.value);
            self.kinds.push(cell.kind);
            if self.formatting {
                self.indexes.extend_from_slice(&cell.xf.to_ne_bytes());
            }
        }
        self.widen(row, self.row.len());
        Ok(())
    }

    pub fn finish(&mut self, sheet: &Bound<'py, PyAny>) -> PyResult<()> {
        if !self.row.is_empty() {
            self.flush()?;
        }
        sheet.setattr("ncols", self.width)?;
        sheet.setattr("nrows", self.values.len())?;
        sheet.setattr("_first_full_rowx", self.first)
    }
}

/// Reuse the same Rowinfo instances as the Python loop.
pub fn row_info(
    guard: &Guard,
    shared: &Bound<'_, PyDict>,
    info: &Bound<'_, PyDict>,
    data: &[u8],
    version: usize,
) -> Found<()> {
    let row = short(data, 0)?;
    if version < 80 && row >= 16384 {
        return Err(Stop::NotMine);
    }
    let a = short(data, 6)?;
    let b = i32::from_le_bytes(field(data, 12)?);
    let key = (a, b);
    let value = if let Some(value) = shared.get_item(key)? {
        value
    } else {
        let value = guard.row_info.bind(shared.py()).call0()?;
        value.setattr("height", a & 0x7fff)?;
        value.setattr("has_default_height", a >> 15)?;
        value.setattr("outline_level", b & 7)?;
        value.setattr("outline_group_starts_ends", (b >> 4) & 1)?;
        value.setattr("hidden", (b >> 5) & 1)?;
        value.setattr("height_mismatch", (b >> 6) & 1)?;
        value.setattr("has_default_xf_index", (b >> 7) & 1)?;
        value.setattr(
            "xf_index",
            if b & 128 == 0 { -1 } else { (b >> 16) & 0xfff },
        )?;
        value.setattr("additional_space_above", (b >> 28) & 1)?;
        value.setattr("additional_space_below", (b >> 29) & 1)?;
        shared.set_item(key, &value)?;
        value
    };
    info.set_item(row, value)?;
    Ok(())
}
