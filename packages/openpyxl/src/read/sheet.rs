//! Streaming worksheet XML reader exposed to Python as `SheetReader`.

use std::collections::HashSet;

use pyo3::prelude::*;
use pyo3::types::PyBytes;
use pyo3::{PyTraverseError, PyVisit, intern};

use crate::stop::Watch;
use crate::types::Types;

use super::date::EpochKind;
use super::row::{RowConfig, RowData, parse_ordinary_row};
use super::sheet_cfg::{Precheck, RowAction, SheetPyRefs, TargetMode, init_sheet};
use super::stream::{StreamDriver, StreamEvent};
use super::xml::ScanErr;

/// Streaming worksheet reader that handles ordinary rows in Rust and delegates rare XML to Python.
#[pyclass(module = "oxiport_openpyxl._core")]
pub struct SheetReader {
    refs: Option<SheetPyRefs>,
    driver: StreamDriver,
    data_only: bool,
    rich_text: bool,
    epoch_kind: EpochKind,
    date_formats: HashSet<u32>,
    timedelta_formats: HashSet<u32>,
    row_counter: i64,
    col_counter: i64,
    sync_from_parser: bool,
    counters_dirty: bool,
    decline_all_rows: bool,
    target_mode: TargetMode,
    row_buf: RowData,
    scratch: String,
    rows_handled: usize,
    watch: Watch,
}

#[pymethods]
impl SheetReader {
    #[new]
    fn new(
        py: Python<'_>,
        types: Py<Types>,
        parser: &Bound<'_, PyAny>,
        target: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let init = init_sheet(py, types, parser, target)?;
        Ok(Self {
            refs: Some(init.refs),
            driver: StreamDriver::new(b"worksheet", Some(b"sheetData"), b"sheetData", b"row"),
            data_only: init.data_only,
            rich_text: init.rich_text,
            epoch_kind: init.epoch_kind,
            date_formats: init.date_formats,
            timedelta_formats: init.timedelta_formats,
            row_counter: 0,
            col_counter: 0,
            sync_from_parser: false,
            counters_dirty: false,
            decline_all_rows: init.decline_all_rows,
            target_mode: init.target_mode,
            row_buf: RowData::default(),
            scratch: String::new(),
            rows_handled: 0,
            watch: Watch::default(),
        })
    }

    /// Feeds the next chunk of input bytes; empty bytes signal end-of-file.
    fn feed(&mut self, data: &Bound<'_, PyBytes>) {
        self.driver.feed(data.as_bytes());
    }

    /// Returns the next finished row tuple, XML piece bytes, `b""` at end, or `None` for more input.
    fn next<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        if self.refs.is_none() {
            return Ok(None);
        }
        if self.sync_from_parser {
            self.pull_counters(py)?;
            self.sync_from_parser = false;
        }
        loop {
            match self.driver.step(self.decline_all_rows) {
                StreamEvent::Broken => return Ok(None),
                StreamEvent::Done => return Ok(Some(PyBytes::new(py, &[]).into_any())),
                StreamEvent::NeedMore => {
                    if self.counters_dirty {
                        self.push_counters(py)?;
                    }
                    return Ok(None);
                }
                StreamEvent::EmitRest => return Ok(self.driver.take_rest(py)),
                StreamEvent::PrefixReady(end) => {
                    self.sync_from_parser = true;
                    return Ok(Some(self.driver.take_piece(py, end)));
                }
                StreamEvent::EnterTail => {
                    if self.counters_dirty {
                        self.push_counters(py)?;
                    }
                    return Ok(self.driver.take_rest(py));
                }
                StreamEvent::EmitDeclined(end) => {
                    return Ok(Some(self.emit_declined(py, end)?));
                }
                StreamEvent::TryItem => {
                    if let Some(out) = self.try_stream_row(py)? {
                        return Ok(Some(out));
                    }
                }
                StreamEvent::TryCompleteItem(end) => {
                    if let Some(out) = self.try_complete_row(py, end)? {
                        return Ok(Some(out));
                    }
                }
            }
        }
    }

    /// Number of rows handled directly by Rust so far.
    #[getter]
    fn rows(&self) -> usize {
        self.rows_handled
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(ref refs) = self.refs {
            refs.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.refs = None;
    }
}

impl SheetReader {
    fn try_stream_row<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        match self.parse_row(py, usize::MAX) {
            Ok(end) => self.apply_or_decline(py, end),
            Err(ScanErr::NeedMore) => {
                self.driver.mark_item_need_more();
                Ok(None)
            }
            Err(ScanErr::Decline) => {
                self.driver.mark_item_declined();
                Ok(None)
            }
        }
    }

    fn try_complete_row<'py>(
        &mut self,
        py: Python<'py>,
        end: usize,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        match self.parse_row(py, end) {
            Ok(parsed_end) if parsed_end == end => self.apply_or_decline(py, end),
            _ => Ok(Some(self.emit_declined(py, end)?)),
        }
    }

    fn parse_row(&mut self, py: Python<'_>, end: usize) -> Result<usize, ScanErr> {
        let mut row = std::mem::take(&mut self.row_buf);
        let bytes = self.driver.buf.rest();
        let bytes = bytes.get(..end).unwrap_or(bytes);
        let result = parse_ordinary_row(bytes, &self.make_row_config(py), &mut row);
        self.row_buf = row;
        result
    }

    fn apply_or_decline<'py>(
        &mut self,
        py: Python<'py>,
        end: usize,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let bounds = match self.refs.as_mut() {
            Some(refs) => match refs.precheck_row(py, self.target_mode, &self.row_buf)? {
                Precheck::Ready(b) => b,
                Precheck::Decline => return Ok(Some(self.emit_declined(py, end)?)),
            },
            None => return Ok(Some(self.emit_declined(py, end)?)),
        };
        self.watch.step()?;
        let row_bytes = self.driver.buf.rest().get(..end).unwrap_or(&[]);
        let Ok(raw) = std::str::from_utf8(row_bytes) else {
            return Ok(Some(self.emit_declined(py, end)?));
        };
        let action = match self.refs.as_ref() {
            Some(refs) => refs.apply_row(
                py,
                self.target_mode,
                bounds,
                raw,
                &self.row_buf,
                &mut self.scratch,
            )?,
            None => RowAction::Declined,
        };
        match action {
            RowAction::Declined => Ok(Some(self.emit_declined(py, end)?)),
            RowAction::BoundCells => {
                self.commit_row(end);
                Ok(None)
            }
            RowAction::EmitTuple(tup) => {
                self.commit_row(end);
                self.push_counters(py)?;
                Ok(Some(tup))
            }
        }
    }

    fn commit_row(&mut self, end: usize) {
        self.driver.buf.consume(end);
        self.row_counter = self.row_buf.row_index;
        self.col_counter = self.row_buf.end_col;
        self.counters_dirty = true;
        self.rows_handled += 1;
    }

    fn emit_declined<'py>(&mut self, py: Python<'py>, end: usize) -> PyResult<Bound<'py, PyAny>> {
        if self.counters_dirty {
            self.push_counters(py)?;
        }
        self.sync_from_parser = true;
        Ok(self.driver.take_piece(py, end))
    }

    fn make_row_config(&self, py: Python<'_>) -> RowConfig<'_> {
        let (shared_strings_len, styles_len) = match self.refs {
            Some(ref r) => (
                r.shared_strings.bind(py).len(),
                r.cell_styles.as_ref().map(|s| s.bind(py).len()),
            ),
            None => (0, None),
        };
        RowConfig {
            main_prefix: &self.driver.main_prefix,
            namespaces: &self.driver.namespaces,
            data_only: self.data_only,
            rich_text: self.rich_text,
            epoch: self.epoch_kind,
            date_formats: &self.date_formats,
            timedelta_formats: &self.timedelta_formats,
            shared_strings_len,
            styles_len,
            row_counter: self.row_counter,
        }
    }

    fn push_counters(&mut self, py: Python<'_>) -> PyResult<()> {
        if let Some(ref refs) = self.refs {
            let parser = refs.parser.bind(py);
            parser.setattr(intern!(py, "row_counter"), self.row_counter)?;
            parser.setattr(intern!(py, "col_counter"), self.col_counter)?;
            self.counters_dirty = false;
        }
        Ok(())
    }

    fn pull_counters(&mut self, py: Python<'_>) -> PyResult<()> {
        if let Some(ref refs) = self.refs {
            let parser = refs.parser.bind(py);
            let rc = parser.getattr(intern!(py, "row_counter"))?.extract::<i64>();
            let cc = parser.getattr(intern!(py, "col_counter"))?.extract::<i64>();
            match (rc, cc) {
                (Ok(r), Ok(c)) => {
                    self.row_counter = r;
                    self.col_counter = c;
                    self.counters_dirty = false;
                }
                _ => self.decline_all_rows = true,
            }
        }
        Ok(())
    }
}
