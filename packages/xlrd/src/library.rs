//! The Python interface to both readers.

use crate::guard::Guard;
use crate::stop::{Found, Stop, finish};
use crate::{sheet, sst};
use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

/// Saved references shared by all workbooks in one interpreter.
#[pyclass(module = "oxiport_xlrd._core")]
#[derive(Debug)]
pub struct Library {
    guard: Option<Guard>,
}

impl Library {
    fn guard(&self) -> Found<&Guard> {
        self.guard.as_ref().ok_or(Stop::NotMine)
    }
}

#[pymethods]
impl Library {
    #[new]
    fn new(
        book: &Bound<'_, PyAny>,
        sheet: &Bound<'_, PyAny>,
        same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            guard: Some(Guard::new(book, sheet, same)?),
        })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(guard) = &self.guard {
            guard.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.guard = None;
    }

    /// Unpack a BIFF8 format record.
    fn xf<'py>(
        &self,
        book: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, pyo3::types::PyTuple>>> {
        finish(self.guard().and_then(|g| {
            g.check_format(book)?;
            crate::xf::decode(data)
        }))
    }

    /// Decode shared strings, or let the Python reader report any damage.
    fn unpack_sst<'py>(
        &self,
        data: &Bound<'py, PyAny>,
        count: &Bound<'py, PyAny>,
    ) -> PyResult<Option<sst::Table<'py>>> {
        finish(self.guard().and_then(|g| {
            g.check_sst(data.py())?;
            sst::read(data, count)
        }))
    }

    /// Return the number of complete records consumed, including the first header.
    fn read_cells<'py>(
        &self,
        sheet: &Bound<'py, PyAny>,
        book: &Bound<'py, PyAny>,
        length: &Bound<'py, PyAny>,
        shared: &Bound<'py, PyDict>,
        mapped: &Bound<'py, PyList>,
        methods: (Bound<'py, PyAny>, Bound<'py, PyAny>),
    ) -> PyResult<Option<usize>> {
        finish(self.guard().and_then(|g| {
            g.check_cells(sheet, book)?;
            sheet::read(
                g,
                sheet,
                book,
                length,
                shared,
                mapped,
                (&methods.0, &methods.1),
            )
        }))
    }
}
