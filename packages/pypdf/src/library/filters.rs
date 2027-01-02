//! Stream filter fast paths on `Library`.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::filters;
use crate::library::Library;
use crate::library::convert::{exact_usize, int_or_number};
use crate::stop::{Found, Stop};

impl Library {
    pub(super) fn lzw_found<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        limit: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyBytes>> {
        let py = data.py();
        self.guard.check_lzw(py)?;
        let bytes = data.cast_exact::<PyBytes>().map_err(|_| Stop::NotMine)?;
        let limit = exact_usize(limit)?;
        let out = filters::run_detached(py, bytes.as_bytes(), |s, w| {
            filters::lzw::decode(s, limit, w)
        })?;
        Ok(PyBytes::new(py, &out))
    }

    pub(super) fn run_length_found<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        limit: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyBytes>> {
        let py = data.py();
        self.guard.check_run_length(py)?;
        let bytes = data.cast_exact::<PyBytes>().map_err(|_| Stop::NotMine)?;
        let limit = exact_usize(limit)?;
        let out = filters::run_detached(py, bytes.as_bytes(), |s, w| {
            filters::run_length::decode(s, limit, w)
        })?;
        Ok(PyBytes::new(py, &out))
    }

    pub(super) fn ascii85_found<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        limit: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyBytes>> {
        let py = data.py();
        self.guard.check_ascii85(py)?;
        let bytes = data.cast_exact::<PyBytes>().map_err(|_| Stop::NotMine)?;
        let limit = exact_usize(limit)?;
        let out = filters::run_detached(py, bytes.as_bytes(), |s, w| {
            filters::ascii85::decode(s, limit, w)
        })?;
        Ok(PyBytes::new(py, &out))
    }

    pub(super) fn predictor_found<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        columns: &Bound<'py, PyAny>,
        row_length: &Bound<'py, PyAny>,
        is_png: bool,
    ) -> Found<Bound<'py, PyBytes>> {
        let py = data.py();
        if is_png {
            self.guard.check_png(py)?;
        } else {
            self.guard.check_tiff(py)?;
        }
        let bytes = data.cast_exact::<PyBytes>().map_err(|_| Stop::NotMine)?;
        let cols = int_or_number(columns, &self.content.number_object)?;
        let row_len = int_or_number(row_length, &self.content.number_object)?;
        let out = filters::run_detached(py, bytes.as_bytes(), |s, w| {
            if is_png {
                filters::png::decode(s, cols, row_len, w)
            } else {
                filters::tiff::decode(s, cols, row_len, w)
            }
        })?;
        Ok(PyBytes::new(py, &out))
    }
}
