//! The fields of a BIFF8 extended format, in Python assignment order.

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

use crate::records::{field, short};
use crate::stop::{Found, Stop};

/// Expand the bit fields while leaving the format objects and checks in Python.
pub fn decode<'py>(data: &Bound<'py, PyAny>) -> Found<Bound<'py, PyTuple>> {
    let bytes = data
        .cast_exact::<PyBytes>()
        .map_err(|_| Stop::NotMine)?
        .as_bytes();
    let parent = short(bytes, 4)?;
    let [align, rotation, indent, used] = field(bytes, 6)?.map(u16::from);
    let edges = border_fields(bytes)?;
    let flag = |n: u32| (used >> n) & 1;
    let fields = [
        short(bytes, 0)?,
        short(bytes, 2)?,
        rotation,
        parent & 1,
        (parent >> 1) & 1,
        (parent >> 2) & 1,
        (parent >> 3) & 1,
        parent >> 4,
        align & 7,
        (align >> 3) & 1,
        (align >> 4) & 7,
        indent & 15,
        (indent >> 4) & 1,
        indent >> 6,
    ];
    let flags = [flag(2), flag(3), flag(4), flag(5), flag(6), flag(7)];
    let mut values = Vec::with_capacity(35);
    values.extend(fields);
    values.extend(flags);
    values.extend(edges);
    Ok(PyTuple::new(data.py(), values)?)
}

fn border_fields(bytes: &[u8]) -> Found<[u16; 15]> {
    let border = u32::from_le_bytes(field(bytes, 10)?);
    let colour = u32::from_le_bytes(field(bytes, 14)?);
    let fill = short(bytes, 18)?;
    let line = |n: u32| ((border >> n) & 15) as u16;
    let side = |n: u32| ((border >> n) & 127) as u16;
    let ink = |n: u32| ((colour >> n) & 127) as u16;
    let edges = [
        line(0),
        line(4),
        line(8),
        line(12),
        side(16),
        side(23),
        ((border >> 30) & 1) as u16,
        (border >> 31) as u16,
        ink(0),
        ink(7),
        ink(14),
        ((colour >> 21) & 15) as u16,
        (colour >> 26) as u16,
        fill & 127,
        (fill >> 7) & 127,
    ];
    Ok(edges)
}
