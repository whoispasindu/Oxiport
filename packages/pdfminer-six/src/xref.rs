//! Read complete, well-formed cross-reference rows in the current buffer.
use crate::stop::{Found, Stop, Watch, finish};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

fn decimal(data: &[u8]) -> Option<u64> {
    if data.is_empty() || data.len() > 20 {
        return None;
    }
    data.iter().try_fold(0u64, |n, c| {
        let digit = c.checked_sub(b'0')?;
        if digit > 9 {
            return None;
        }
        n.checked_mul(10)?.checked_add(u64::from(digit))
    })
}

fn row(data: &[u8]) -> Option<(usize, Option<(u64, u64)>)> {
    let end = data.iter().position(|c| matches!(c, b'\r' | b'\n'))?;
    let mut size = end.checked_add(1)?;
    if data.get(end) == Some(&b'\r') && *data.get(size)? == b'\n' {
        size = size.checked_add(1)?;
    }
    let mut fields = data.get(..end)?.trim_ascii().split(|&c| c == b' ');
    let pos = fields.next()?;
    let generation = fields.next()?;
    let flag = fields.next()?;
    if fields.next().is_some() {
        return None;
    }
    let offset = match flag {
        b"n" => Some((decimal(pos)?, decimal(generation)?)),
        b"f" => None,
        _ => return None,
    };
    Some((size, offset))
}

fn read(
    offsets: &Bound<'_, PyDict>,
    buf: &[u8],
    mut start: usize,
    first: u64,
    end: u64,
) -> Found<(u64, usize)> {
    let mut id = first;
    let mut watch = Watch::default();
    while id < end {
        watch.step()?;
        let Some((len, entry)) = buf.get(start..).and_then(row) else {
            break;
        };
        if let Some((pos, generation)) = entry {
            offsets.set_item(id, (offsets.py().None(), pos, generation))?;
        }
        start = start.checked_add(len).ok_or(Stop::NotMine)?;
        id = id.checked_add(1).ok_or(Stop::NotMine)?;
    }
    if first == id {
        return Err(Stop::NotMine);
    }
    Ok((id, start))
}

#[pyfunction]
pub fn offsets(
    table: &Bound<'_, PyDict>,
    buf: &Bound<'_, PyBytes>,
    start: usize,
    first: u64,
    end: u64,
) -> PyResult<Option<(u64, usize)>> {
    finish(read(table, buf.as_bytes(), start, first, end))
}
