//! Streaming shared strings XML reader exposed to Python as `StringReader`.

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList, PyString};
use pyo3::{PyTraverseError, PyVisit};

use crate::stop::Watch;

use super::si::{SiResult, parse_ordinary_si};
use super::stream::{StreamDriver, StreamEvent};
use super::xml::ScanErr;

/// Streaming reader for `sharedStrings.xml` that appends ordinary `<si>` strings directly in Rust.
#[pyclass(module = "oxiport_openpyxl._core")]
pub struct StringReader {
    found: Option<Py<PyList>>,
    driver: StreamDriver,
    arena: String,
    runs_buf: String,
    watch: Watch,
}

#[pymethods]
impl StringReader {
    #[new]
    fn new(found: &Bound<'_, PyList>) -> Self {
        Self {
            found: Some(found.clone().unbind()),
            driver: StreamDriver::new(b"sst", None, b"sst", b"si"),
            arena: String::new(),
            runs_buf: String::new(),
            watch: Watch::default(),
        }
    }

    /// Feeds the next chunk of input bytes; empty bytes signal end-of-file.
    fn feed(&mut self, data: &Bound<'_, PyBytes>) {
        self.driver.feed(data.as_bytes());
    }

    /// Appends complete ordinary `<si>` entries and stops only for an XML piece, end, or more input.
    fn next<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        if self.found.is_none() {
            return Ok(None);
        }
        loop {
            match self.driver.step(false) {
                StreamEvent::Broken | StreamEvent::NeedMore => return Ok(None),
                StreamEvent::Done => return Ok(Some(PyBytes::new(py, &[]).into_any())),
                StreamEvent::EmitRest | StreamEvent::EnterTail => {
                    return Ok(self.driver.take_rest(py));
                }
                StreamEvent::PrefixReady(end) | StreamEvent::EmitDeclined(end) => {
                    return Ok(Some(self.driver.take_piece(py, end)));
                }
                StreamEvent::TryItem => self.try_stream_si(py)?,
                StreamEvent::TryCompleteItem(end) => {
                    if let Some(piece) = self.try_complete_si(py, end)? {
                        return Ok(Some(piece));
                    }
                }
            }
        }
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(ref found) = self.found {
            visit.call(found)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.found = None;
    }
}

impl StringReader {
    fn try_stream_si(&mut self, py: Python<'_>) -> PyResult<()> {
        match parse_ordinary_si(
            self.driver.buf.rest(),
            &self.driver.main_prefix,
            &mut self.arena,
            &mut self.runs_buf,
        ) {
            Ok((res, end)) => self.append_si(py, end, res),
            Err(ScanErr::NeedMore) => {
                self.driver.mark_item_need_more();
                Ok(())
            }
            Err(ScanErr::Decline) => {
                self.driver.mark_item_declined();
                Ok(())
            }
        }
    }

    fn try_complete_si<'py>(
        &mut self,
        py: Python<'py>,
        end: usize,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let slice = self.driver.buf.rest().get(..end).unwrap_or(&[]);
        match parse_ordinary_si(
            slice,
            &self.driver.main_prefix,
            &mut self.arena,
            &mut self.runs_buf,
        ) {
            Ok((res, parsed_end)) if parsed_end == end => {
                self.append_si(py, end, res)?;
                Ok(None)
            }
            _ => Ok(Some(self.driver.take_piece(py, end))),
        }
    }

    fn append_si(&mut self, py: Python<'_>, end: usize, res: SiResult) -> PyResult<()> {
        self.watch.step()?;
        let Some(ref found) = self.found else {
            return Ok(());
        };
        let raw =
            std::str::from_utf8(self.driver.buf.rest().get(..end).unwrap_or(&[])).unwrap_or("");
        let text = match res {
            SiResult::Empty => "",
            SiResult::Direct(tr) => tr.resolve(raw, &self.arena).unwrap_or(""),
            SiResult::Runs => &self.runs_buf,
        };
        let py_str = if text.contains("x005F_") {
            PyString::new(py, &text.replace("x005F_", ""))
        } else {
            PyString::new(py, text)
        };
        found.bind(py).append(py_str)?;
        self.driver.buf.consume(end);
        Ok(())
    }
}
