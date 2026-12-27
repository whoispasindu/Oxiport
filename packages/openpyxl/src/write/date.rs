//! Date and time value classification and Excel serial conversion.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyFloat, PyInt};

use crate::stop::{Found, Stop};
use crate::types::Types;
use crate::write::RowWriter;
use crate::write::xml::{self, CellPos};

/// Which of the four Python date/time classes a value belongs to.
#[derive(Clone, Copy)]
pub enum DateKind {
    Datetime = 0,
    Date = 1,
    Time = 2,
    Timedelta = 3,
}

impl DateKind {
    /// Index into `RowWriter`'s four-slot date style cache.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Whether objects of this class carry a `tzinfo` attribute.
    pub fn has_tzinfo(self) -> bool {
        matches!(self, Self::Datetime | Self::Time)
    }
}

/// Identifies an exact Python `datetime`, `date`, `time`, or `timedelta`.
pub fn date_kind(types: &Types, value: &Bound<'_, PyAny>) -> Option<DateKind> {
    let cls = value.get_type();
    let cls_any = cls.as_any();
    if types.datetime.is(cls_any) {
        Some(DateKind::Datetime)
    } else if types.date.is(cls_any) {
        Some(DateKind::Date)
    } else if types.time.is(cls_any) {
        Some(DateKind::Time)
    } else if types.timedelta.is(cls_any) {
        Some(DateKind::Timedelta)
    } else {
        None
    }
}

/// Declines values whose `tzinfo` is not `None`.
pub fn check_date_tz(py: Python<'_>, kind: DateKind, value: &Bound<'_, PyAny>) -> Found<()> {
    if kind.has_tzinfo() && !value.getattr(intern!(py, "tzinfo"))?.is_none() {
        return Err(Stop::NotMine);
    }
    Ok(())
}

/// Converts a date/time value with `to_excel` and writes it as a numeric cell.
pub fn write_date_with_epoch(
    py: Python<'_>,
    writer: &RowWriter,
    pos: CellPos,
    epoch: &Bound<'_, PyAny>,
    value: &Bound<'_, PyAny>,
    out: &mut Vec<u8>,
) -> Found<()> {
    let serial = writer.types()?.to_excel.bind(py).call1((value, epoch))?;
    if let Ok(f) = serial.cast_exact::<PyFloat>() {
        xml::write_float_cell(out, pos, f.value(), writer.lxml())
    } else if let Ok(i) = serial.cast_exact::<PyInt>() {
        let Ok(n) = i.as_any().extract::<i64>() else {
            return Err(Stop::NotMine);
        };
        xml::write_int_cell(out, pos, n)
    } else {
        Err(Stop::NotMine)
    }
}
