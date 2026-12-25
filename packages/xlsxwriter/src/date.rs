//! Dates as Excel counts them.

use pyo3::intern;
use pyo3::prelude::*;

/// The number of the day before Excel's first day, 1899-12-31, in Python.
const EPOCH: i64 = 693_595;
/// 1904-01-01 in Python.
const EPOCH_1904: i64 = 695_056;
const SECONDS: f64 = 86_400.0;
/// Excel believes that there was a 29 February 1900. This is its number.
const FALSE_DAY: f64 = 60.0;

/// The number of a `datetime.date`, or of a `datetime.datetime` without a time zone.
pub fn number(date: &Bound<'_, PyAny>, has_time: bool, is_1904: bool) -> PyResult<Option<f64>> {
    let py = date.py();
    let epoch = if is_1904 { EPOCH_1904 } else { EPOCH };
    let day = date
        .call_method0(intern!(py, "toordinal"))?
        .extract::<i64>()?;
    let Ok(days) = i32::try_from(day - epoch).map(f64::from) else {
        return Ok(None);
    };
    let mut number = days;
    if has_time {
        if !date.getattr(intern!(py, "tzinfo"))?.is_none() {
            return Ok(None);
        }
        let part = |name| date.getattr(name)?.extract::<u32>();
        let seconds = part(intern!(py, "hour"))? * 3600
            + part(intern!(py, "minute"))? * 60
            + part(intern!(py, "second"))?;
        let micros = part(intern!(py, "microsecond"))?;
        number = days + (f64::from(seconds) + f64::from(micros) / 1e6) / SECONDS;
        if day == EPOCH + 1 {
            number -= 1.0;
        }
    }
    if !is_1904 && number >= FALSE_DAY {
        number += 1.0;
    }
    Ok(Some(number))
}
