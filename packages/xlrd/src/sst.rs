//! BIFF8 shared strings. A CONTINUE inside text starts with a new encoding flag.

use crate::stop::{Found, Stop, Watch};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyInt, PyList, PyString};

/// The strings in index order and their optional formatting runs.
pub type Table<'py> = (Bound<'py, PyList>, Bound<'py, PyDict>);

struct Parts<'a> {
    bytes: &'a [u8],
    rest: std::slice::Iter<'a, Bound<'a, PyBytes>>,
}

impl<'a> Parts<'a> {
    fn take(&mut self, n: usize) -> Found<&'a [u8]> {
        let (head, tail) = self.bytes.split_at_checked(n).ok_or(Stop::NotMine)?;
        self.bytes = tail;
        Ok(head)
    }

    fn next(&mut self) -> Found<()> {
        self.bytes = self.rest.next().ok_or(Stop::NotMine)?.as_bytes();
        Ok(())
    }

    fn byte(&mut self) -> Found<u8> {
        self.take(1)?.first().copied().ok_or(Stop::NotMine)
    }

    fn short(&mut self) -> Found<u16> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| Stop::NotMine)?,
        ))
    }

    fn text(&mut self, mut count: usize, mut flags: u8, watch: &mut Watch) -> Found<String> {
        let mut text = String::new();
        loop {
            let width = if flags & 1 == 0 { 1 } else { 2 };
            let n = count.min(self.bytes.len() / width);
            let bytes = self.take(n.saturating_mul(width))?;
            append(&mut text, bytes, width == 2, watch)?;
            count = count.saturating_sub(n);
            if count == 0 {
                return Ok(text);
            }
            if !self.bytes.is_empty() {
                return Err(Stop::NotMine);
            }
            watch.step()?;
            self.next()?;
            flags = self.byte()?;
            if flags > 1 {
                return Err(Stop::NotMine);
            }
        }
    }

    fn string(&mut self, watch: &mut Watch) -> Found<(String, u16, usize)> {
        let count = usize::from(self.short()?);
        let flags = self.byte()?;
        if flags & !13 != 0 {
            return Err(Stop::NotMine);
        }
        let runs = if flags & 8 != 0 { self.short()? } else { 0 };
        let skip = if flags & 4 != 0 {
            let raw = self.take(4)?.try_into().map_err(|_| Stop::NotMine)?;
            usize::try_from(i32::from_le_bytes(raw)).map_err(|_| Stop::NotMine)?
        } else {
            0
        };
        Ok((self.text(count, flags, watch)?, runs, skip))
    }

    fn runs(
        &mut self,
        table: &Bound<'_, PyDict>,
        index: usize,
        n: u16,
        watch: &mut Watch,
    ) -> Found<()> {
        let runs = PyList::empty(table.py());
        for _ in 0..n {
            watch.step()?;
            if self.bytes.is_empty() {
                self.next()?;
            }
            runs.append((self.short()?, self.short()?))?;
        }
        table.set_item(index, runs)?;
        Ok(())
    }

    fn skip(&mut self, n: usize) -> Found<()> {
        if n > self.bytes.len() {
            let extra = n.saturating_sub(self.bytes.len());
            self.next()?;
            self.take(extra)?;
        } else {
            self.take(n)?;
            if self.bytes.is_empty() && self.rest.len() > 0 {
                self.next()?;
            }
        }
        Ok(())
    }
}

/// Decode each segment separately so a split surrogate pair goes back to Python.
pub fn append(text: &mut String, bytes: &[u8], wide: bool, watch: &mut Watch) -> Found<()> {
    if bytes.len() > 8192 {
        Python::attach(|py| py.detach(|| decode(text, bytes, wide, watch)))
    } else {
        decode(text, bytes, wide, watch)
    }
}

fn decode(text: &mut String, bytes: &[u8], wide: bool, watch: &mut Watch) -> Found<()> {
    if wide {
        let (pairs, tail) = bytes.as_chunks::<2>();
        if !tail.is_empty() {
            return Err(Stop::NotMine);
        }
        let units = pairs.iter().copied().map(u16::from_le_bytes);
        for c in char::decode_utf16(units) {
            watch.step()?;
            text.push(c.map_err(|_| Stop::NotMine)?);
        }
    } else if bytes.is_ascii() {
        text.push_str(std::str::from_utf8(bytes).map_err(|_| Stop::NotMine)?);
    } else {
        for &b in bytes {
            watch.step()?;
            text.push(char::from(b));
        }
    }
    Ok(())
}

/// Read only exact lists of byte strings. No allocation uses the file's string count.
pub fn read<'py>(data: &Bound<'py, PyAny>, count: &Bound<'py, PyAny>) -> Found<Table<'py>> {
    let py = data.py();
    let count = count
        .cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<usize>()
        .map_err(|_| Stop::NotMine)?;
    let list = data.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    let mut watch = Watch::default();
    let mut chunks = Vec::new();
    for part in list.iter() {
        watch.step()?;
        chunks.push(
            part.cast_into_exact::<PyBytes>()
                .map_err(|_| Stop::NotMine)?,
        );
    }
    let mut parts = Parts {
        bytes: &[],
        rest: chunks.iter(),
    };
    parts.next()?;
    parts.take(8)?;
    let strings = PyList::empty(py);
    let runs = PyDict::new(py);
    for index in 0..count {
        watch.step()?;
        if let Some([lo, hi, 0]) = parts.bytes.first_chunk::<3>().copied() {
            let len = usize::from(u16::from_le_bytes([lo, hi]));
            if let Some(raw) = parts.bytes.get(3..).and_then(|s| s.get(..len))
                && raw.is_ascii()
                && let Ok(text) = std::str::from_utf8(raw)
            {
                strings.append(PyString::new(py, text))?;
                parts.skip(len.saturating_add(3))?;
                continue;
            }
        }
        let (text, n, skip) = parts.string(&mut watch)?;
        if n > 0 {
            parts.runs(&runs, index, n, &mut watch)?;
        }
        parts.skip(skip)?;
        strings.append(PyString::new(py, &text))?;
    }
    Ok((strings, runs))
}
