//! Expand plain ToUnicode mappings after validating the entire line.

use crate::stop::{Found, Stop::NotMine, Watch};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString};

const LIMIT: usize = 100_000;

fn hex(token: &[u8]) -> Found<u16> {
    if !matches!(token.len(), 2 | 4) || !token.iter().all(u8::is_ascii_hexdigit) {
        return Err(NotMine);
    }
    let text = std::str::from_utf8(token).map_err(|_| NotMine)?;
    u16::from_str_radix(text, 16).map_err(|_| NotMine)
}

struct Range {
    first: u16,
    last: u16,
    destination: u16,
    width: usize,
}

fn range(line: &[u8], available: usize) -> Found<Range> {
    let mut parts = line
        .split(|b| b.is_ascii_whitespace() || *b == 11)
        .filter(|x| !x.is_empty());
    let a = parts.next().ok_or(NotMine)?;
    let b = parts.next().ok_or(NotMine)?;
    let destination = hex(parts.next().ok_or(NotMine)?)?;
    if parts.next().is_some() {
        return Err(NotMine);
    }
    let first = hex(a)?;
    let last = hex(b)?;
    let distance = last.checked_sub(first).ok_or(NotMine)?;
    destination.checked_add(distance).ok_or(NotMine)?;
    if usize::from(distance) >= available {
        return Err(NotMine);
    }
    Ok(Range {
        first,
        last,
        destination,
        width: a.len().max(b.len()) / 2,
    })
}

fn pairs(line: &[u8], available: usize) -> Found<(usize, Vec<(u16, u16)>)> {
    let mut parts = line
        .split(|&b| b == b' ')
        .filter(|x| !x.is_empty())
        .peekable();
    let width = parts.peek().ok_or(NotMine)?.len();
    let mut pairs = Vec::new();
    let mut watch = Watch::default();
    while let Some(source) = parts.next() {
        watch.step()?;
        if source.len() != width || pairs.len() >= available {
            return Err(NotMine);
        }
        pairs.push((hex(source)?, hex(parts.next().ok_or(NotMine)?)?));
    }
    Ok((width / 2, pairs))
}

fn character(py: Python<'_>, code: u16) -> PyResult<Bound<'_, PyAny>> {
    if let Some(c) = char::from_u32(u32::from(code)) {
        return Ok(PyString::new(py, c.encode_utf8(&mut [0; 4])).into_any());
    }
    PyBytes::new(py, &code.to_be_bytes()).call_method1("decode", ("utf-16-be", "surrogatepass"))
}

fn fill(
    map: &Bound<'_, PyDict>,
    entries: &Bound<'_, PyList>,
    width: usize,
    values: impl IntoIterator<Item = (u16, u16)>,
) -> PyResult<()> {
    let py = map.py();
    map.set_item(-1, width)?;
    let mut watch = Watch::default();
    for (source, destination) in values {
        watch.step()?;
        map.set_item(character(py, source)?, character(py, destination)?)?;
        entries.append(source)?;
    }
    Ok(())
}

pub fn parse(
    line: &Bound<'_, PyAny>,
    map: &Bound<'_, PyAny>,
    entries: &Bound<'_, PyAny>,
    is_range: bool,
) -> Found<bool> {
    let py = line.py();
    let line = line
        .cast_exact::<PyBytes>()
        .map_err(|_| NotMine)?
        .as_bytes();
    let map = map.cast_exact::<PyDict>().map_err(|_| NotMine)?;
    let entries = entries.cast_exact::<PyList>().map_err(|_| NotMine)?;
    let available = LIMIT.checked_sub(entries.len()).ok_or(NotMine)?;
    if line.len() > 2_000_000 {
        return Err(NotMine);
    }
    if is_range {
        let r = range(line, available)?;
        fill(
            map,
            entries,
            r.width,
            (r.first..=r.last).zip(r.destination..=u16::MAX),
        )?;
    } else {
        let (width, values) = if line.len() > 4096 {
            py.detach(|| pairs(line, available))?
        } else {
            pairs(line, available)?
        };
        if entries.len().saturating_add(values.len()) > LIMIT {
            return Err(NotMine);
        }
        fill(map, entries, width, values)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_before_expanding() {
        assert!(range(b"0000 FFFF 0000", 65536).is_ok());
        assert!(range(b"00 FF 0001", 255).is_err());
        for data in [
            b"00 FF FFFF".as_slice(),
            b"-1 02 0020",
            b"01 02 0x01",
            b"01 02 0_01",
            b"01 02 [ 20 ]",
            b"01 02 123",
        ] {
            assert!(range(data, LIMIT).is_err());
        }
    }
    #[test]
    fn checks_every_pair() {
        assert_eq!(
            pairs(b"00 0041  02 42", 2).ok(),
            Some((1, vec![(0, 65), (2, 66)]))
        );
        assert!(pairs(b"01 0041 02 04", 1).is_err());
        assert!(pairs(b"01 0041 02", 2).is_err());
        assert!(pairs(b"01 0041 0002 0042", 2).is_err());
    }
}
