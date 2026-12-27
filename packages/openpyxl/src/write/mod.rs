//! Fast XML row writer for normal and write-only worksheets.

mod cell;
mod date;
mod names;
mod number;
mod rows;
mod text;
mod values;
mod xml;

use std::collections::HashMap;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyInt};

use crate::stop::{Found, Stop, Watch, finish};
use crate::types::Types;

/// Writes worksheet rows to XML bytes, declining rare cases to Python.
#[pyclass(module = "oxiport_openpyxl._core")]
pub struct RowWriter {
    types: Option<Py<Types>>,
    sheet: Option<Py<PyAny>>,
    lxml: bool,
    styles: HashMap<Vec<u8>, i64>,
    date_styles: [Option<i64>; 4],
    watch: Watch,
    buf: Vec<u8>,
}

#[pymethods]
impl RowWriter {
    #[new]
    fn new(types: Py<Types>, sheet: Py<PyAny>, lxml: bool) -> Self {
        Self {
            types: Some(types),
            sheet: Some(sheet),
            lxml,
            styles: HashMap::new(),
            date_styles: [None; 4],
            watch: Watch::default(),
            buf: Vec::new(),
        }
    }

    fn rows(
        slf: &Bound<'_, Self>,
        cells: &Bound<'_, PyAny>,
        row_dimensions: &Bound<'_, PyAny>,
    ) -> PyResult<Option<Py<rows::RowIter>>> {
        rows::make_iter(slf.py(), slf, cells, row_dimensions)
    }

    fn values(
        &mut self,
        py: Python<'_>,
        row: &Bound<'_, PyAny>,
        row_index: &Bound<'_, PyAny>,
    ) -> PyResult<Option<Py<PyBytes>>> {
        let mut buf = std::mem::take(&mut self.buf);
        buf.clear();
        let result = values::write_values(py, self, row, row_index, &mut buf);
        self.buf = buf;
        finish(result)
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(ref obj) = self.types {
            visit.call(obj)?;
        }
        if let Some(ref obj) = self.sheet {
            visit.call(obj)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.types = None;
        self.sheet = None;
    }
}

impl RowWriter {
    pub(crate) fn types(&self) -> Found<&Types> {
        self.types.as_ref().map(Py::get).ok_or(Stop::NotMine)
    }

    pub(crate) fn lxml(&self) -> bool {
        self.lxml
    }

    pub(crate) fn watch_step(&mut self) -> PyResult<()> {
        self.watch.step()
    }

    pub(crate) fn is_sheet(&self, obj: &Bound<'_, PyAny>) -> Found<bool> {
        Ok(self.sheet.as_ref().ok_or(Stop::NotMine)?.is(obj))
    }

    pub(crate) fn sheet_row_dimensions<'py>(&self, py: Python<'py>) -> Found<Bound<'py, PyAny>> {
        let sheet = self.sheet.as_ref().ok_or(Stop::NotMine)?.bind(py);
        Ok(sheet.getattr(intern!(py, "row_dimensions"))?)
    }

    pub(crate) fn workbook_epoch<'py>(&self, py: Python<'py>) -> Found<Bound<'py, PyAny>> {
        let sheet = self.sheet.as_ref().ok_or(Stop::NotMine)?.bind(py);
        let wb = sheet.getattr(intern!(py, "parent"))?;
        if wb.getattr(intern!(py, "iso_dates"))?.is_truthy()? {
            return Err(Stop::NotMine);
        }
        Ok(wb.getattr(intern!(py, "epoch"))?)
    }

    pub(crate) fn read_style_bytes<'py>(
        &self,
        py: Python<'py>,
        style_obj: &Bound<'py, PyAny>,
    ) -> Found<Option<Bound<'py, PyBytes>>> {
        if style_obj.is_none() {
            return Ok(None);
        }
        if !self.types()?.style_array.is(style_obj.get_type().as_any()) {
            return Err(Stop::NotMine);
        }
        let raw = style_obj.call_method0(intern!(py, "tobytes"))?;
        let Ok(bytes) = raw.cast_exact::<PyBytes>() else {
            return Err(Stop::NotMine);
        };
        if bytes.as_bytes().iter().all(|&b| b == 0) {
            return Ok(None);
        }
        Ok(Some(bytes.clone()))
    }

    pub(crate) fn register_style(
        &mut self,
        py: Python<'_>,
        style_obj: &Bound<'_, PyAny>,
        bytes: &[u8],
    ) -> Found<i64> {
        if let Some(&id) = self.styles.get(bytes) {
            return Ok(id);
        }
        let sheet = self.sheet.as_ref().ok_or(Stop::NotMine)?.bind(py);
        let cell_styles = sheet
            .getattr(intern!(py, "parent"))?
            .getattr(intern!(py, "_cell_styles"))?;
        let id_obj = cell_styles.call_method1(intern!(py, "add"), (style_obj,))?;
        let Ok(id_int) = id_obj.cast_exact::<PyInt>() else {
            return Err(Stop::NotMine);
        };
        let Ok(id) = id_int.as_any().extract::<i64>() else {
            return Err(Stop::NotMine);
        };
        self.styles.insert(bytes.to_vec(), id);
        Ok(id)
    }

    pub(crate) fn date_style(
        &mut self,
        py: Python<'_>,
        kind: date::DateKind,
        value: &Bound<'_, PyAny>,
    ) -> Found<i64> {
        if let Some(id) = self.date_styles.get(kind.index()).copied().flatten() {
            return Ok(id);
        }
        let sheet = self.sheet.as_ref().ok_or(Stop::NotMine)?.bind(py);
        let temp = self
            .types()?
            .write_only_cell
            .bind(py)
            .call1((sheet, value))?;
        let style_obj = temp.getattr(intern!(py, "_style"))?;
        let Some(bytes) = self.read_style_bytes(py, &style_obj)? else {
            return Err(Stop::NotMine);
        };
        let id = self.register_style(py, &style_obj, bytes.as_bytes())?;
        if let Some(slot) = self.date_styles.get_mut(kind.index()) {
            *slot = Some(id);
        }
        Ok(id)
    }
}
