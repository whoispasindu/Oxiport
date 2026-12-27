//! Validate a ToUnicode block before extending the original dictionary.
use crate::stop::{Found, Stop, Watch, finish};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyInt, PyList, PyString};

fn bytes<'py>(value: &Bound<'py, PyAny>) -> Found<Bound<'py, PyBytes>> {
    let data = value.cast_exact::<PyBytes>().map_err(|_| Stop::NotMine)?;
    if data.as_bytes().len() > 64 {
        return Err(Stop::NotMine);
    }
    Ok(data.clone())
}

fn unpack(data: &[u8]) -> Found<u32> {
    if data.len() > 4 {
        return Err(Stop::NotMine);
    }
    Ok(data.iter().fold(0, |n, &c| (n << 8) | u32::from(c)))
}

fn integer(obj: &Bound<'_, PyAny>) -> Found<u32> {
    if !obj.is_exact_instance_of::<PyInt>() {
        return Err(Stop::NotMine);
    }
    obj.extract().map_err(|_| Stop::NotMine)
}

enum Entry<'py> {
    One(u32, Bound<'py, PyBytes>),
    Range {
        cid: u32,
        base: u32,
        size: usize,
        count: u32,
    },
}

fn range<'py>(
    first: &Bound<'py, PyAny>,
    last: &Bound<'py, PyAny>,
    code: &Bound<'py, PyAny>,
    bf: bool,
) -> Found<Entry<'py>> {
    let start = bytes(first)?;
    let end = bytes(last)?;
    if start.as_bytes().len() != end.as_bytes().len() {
        return Err(Stop::NotMine);
    }
    let lo = unpack(start.as_bytes())?;
    let hi = unpack(end.as_bytes())?;
    let count = hi
        .checked_sub(lo)
        .and_then(|n| n.checked_add(1))
        .ok_or(Stop::NotMine)?;
    let (cid, base, size) = if bf {
        let raw = bytes(code)?;
        (lo, unpack(raw.as_bytes())?, raw.as_bytes().len())
    } else {
        (integer(code)?, lo, start.as_bytes().len())
    };
    if count > 65536
        || size == 0
        || base.checked_add(count).is_none()
        || cid.checked_add(count).is_none()
    {
        return Err(Stop::NotMine);
    }
    Ok(Entry::Range {
        cid,
        base,
        size,
        count,
    })
}

fn plan<'py>(
    items: &Bound<'py, PyList>,
    bf: bool,
    ranges: bool,
    watch: &mut Watch,
) -> Found<Vec<Entry<'py>>> {
    let mut iter = items.iter();
    let mut entries = Vec::new();
    while let Some(a) = iter.next() {
        watch.step()?;
        let b = iter.next().ok_or(Stop::NotMine)?;
        if ranges {
            let code = iter.next().ok_or(Stop::NotMine)?;
            entries.push(range(&a, &b, &code, bf)?);
        } else {
            let cid = if bf {
                unpack(bytes(&a)?.as_bytes())?
            } else {
                integer(&a)?
            };
            entries.push(Entry::One(cid, bytes(&b)?));
        }
    }
    Ok(entries)
}

fn insert(table: &Bound<'_, PyDict>, cid: u32, data: &[u8]) -> PyResult<()> {
    let py = table.py();
    let mut buf = [0; 4];
    let text = if let [a, b] = data {
        let unit = u16::from_be_bytes([*a, *b]);
        let s = char::from_u32(u32::from(unit)).map_or("", |c| c.encode_utf8(&mut buf));
        PyString::new(py, s)
    } else {
        let pairs = data
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_be_bytes);
        let s: String = char::decode_utf16(pairs).flatten().collect();
        PyString::new(py, &s)
    };
    if text.eq("\u{a0}")
        && let Some(old) = table.get_item(cid)?
        && old.eq(" ")?
    {
        return Ok(());
    }
    table.set_item(cid, text)
}

fn apply(
    table: &Bound<'_, PyDict>,
    items: &Bound<'_, PyList>,
    bf: bool,
    ranges: bool,
) -> Found<bool> {
    let mut watch = Watch::default();
    for entry in plan(items, bf, ranges, &mut watch)? {
        watch.step()?;
        match entry {
            Entry::One(cid, raw) => insert(table, cid, raw.as_bytes())?,
            Entry::Range {
                cid,
                base,
                size,
                count,
            } => {
                let offset = 4usize.checked_sub(size).ok_or(Stop::NotMine)?;
                for i in 0..count {
                    watch.step()?;
                    let value = base.checked_add(i).ok_or(Stop::NotMine)?.to_be_bytes();
                    let key = cid.checked_add(i).ok_or(Stop::NotMine)?;
                    insert(table, key, value.get(offset..).ok_or(Stop::NotMine)?)?;
                }
            }
        }
    }
    Ok(true)
}

#[pyfunction]
pub fn mappings(
    table: &Bound<'_, PyDict>,
    items: &Bound<'_, PyList>,
    bf: bool,
    ranges: bool,
) -> PyResult<Option<bool>> {
    finish(apply(table, items, bf, ranges))
}

/// Decode directly into a private rendering run, keeping public generators lazy.
pub fn decode(
    table: &Bound<'_, PyDict>,
    data: &[u8],
    watch: &mut Watch,
    mut draw: impl FnMut(u32) -> Found<()>,
) -> Found<()> {
    let mut branch = table.clone();
    for &byte in data {
        watch.step()?;
        if let Some(value) = branch.get_item(byte)? {
            if value.is_exact_instance_of::<PyInt>() {
                draw(integer(&value)?)?;
            } else {
                branch = value.cast_into_exact().map_err(|_| Stop::NotMine)?;
                continue;
            }
        }
        branch = table.clone();
    }
    Ok(())
}
