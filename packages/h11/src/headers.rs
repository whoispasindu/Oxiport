//! Header validation, storage and comma-separated fields.

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList, PyTuple};

use crate::grammar;
use crate::names::Names;
use crate::objects::{attr, bytes, field, header_line, require, sequence, slots};
use crate::stop::{Found, Stop, Watch};

#[derive(Debug)]
struct Header<'py> {
    raw: Bound<'py, PyBytes>,
    name: Bound<'py, PyBytes>,
    value: Bound<'py, PyBytes>,
}

#[derive(Debug, Default)]
pub struct Fields<'py> {
    rows: Vec<Header<'py>>,
    length: Option<Bound<'py, PyBytes>>,
    pub chunked: bool,
    hosts: usize,
}

fn content_length(value: &[u8]) -> Option<&[u8]> {
    let mut parts = value.split(|&c| c == b',').map(grammar::strip);
    let first = parts.next()?;
    if first.is_empty() || first.len() > 18 || !first.iter().all(u8::is_ascii_digit) {
        return None;
    }
    parts.all(|v| v == first).then_some(first)
}

impl<'py> Fields<'py> {
    pub fn normalize(input: &Bound<'py, PyAny>, parsed: bool) -> Found<Self> {
        let mut fields = Self::default();
        let mut watch = Watch::default();
        for index in 0..sequence(input)? {
            watch.step()?;
            let row = input.get_item(index)?;
            require(sequence(&row)? == 2)?;
            let raw = field(&row.get_item(0)?, parsed)?;
            let value = field(&row.get_item(1)?, parsed)?;
            fields.add(raw, value)?;
        }
        Ok(fields)
    }

    pub fn add(&mut self, raw: Bound<'py, PyBytes>, value: Bound<'py, PyBytes>) -> Found<()> {
        let py = raw.py();
        let key = raw.as_bytes();
        let data = value.as_bytes();
        header_line(py, key, data)?;
        let name = PyBytes::new(py, &key.to_ascii_lowercase());
        let mut item = Header { raw, name, value };
        match item.name.as_bytes() {
            b"content-length" => {
                let data = item.value.as_bytes();
                let length = content_length(data).ok_or(Stop::NotMine)?;
                if let Some(old) = &self.length {
                    return require(old.as_bytes() == length);
                }
                if length.len() != data.len() {
                    item.value = PyBytes::new(py, length);
                }
                self.length = Some(item.value.clone());
            }
            b"transfer-encoding" => {
                require(!self.chunked && item.value.as_bytes().eq_ignore_ascii_case(b"chunked"))?;
                item.value = PyBytes::new(py, b"chunked");
                self.chunked = true;
            }
            b"host" => self.hosts = self.hosts.saturating_add(1),
            _ => {}
        }
        self.rows.push(item);
        Ok(())
    }

    pub fn object(&self, py: Python<'py>, names: &Names) -> Found<Bound<'py, PyAny>> {
        let items = PyList::empty(py);
        let mut watch = Watch::default();
        for row in &self.rows {
            watch.step()?;
            items.append((&row.raw, &row.name, &row.value))?;
        }
        let obj = names.new_object.bind(py).call1((&names.headers,))?;
        slots!(names, &obj, "_full_items" => items);
        Ok(obj)
    }

    pub fn existing(names: &Names, headers: &Bound<'py, PyAny>) -> Found<Self> {
        require(headers.get_type().is(&names.headers))?;
        let items = attr!(headers, "_full_items");
        let list = items.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
        let mut fields = Self::default();
        let mut watch = Watch::default();
        for row in list.iter() {
            watch.step()?;
            let triple = row.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
            require(triple.len() == 3)?;
            let raw = bytes(&triple.get_item(0)?)?;
            let name = bytes(&triple.get_item(1)?)?;
            let value = bytes(&triple.get_item(2)?)?;
            require(raw.as_bytes().eq_ignore_ascii_case(name.as_bytes()))?;
            require(!name.as_bytes().iter().any(u8::is_ascii_uppercase))?;
            match name.as_bytes() {
                b"host" => fields.hosts = fields.hosts.saturating_add(1),
                b"content-length" => {
                    require(fields.length.is_none())?;
                    require(content_length(value.as_bytes()) == Some(value.as_bytes()))?;
                    fields.length = Some(value.clone());
                }
                b"transfer-encoding" => {
                    require(!fields.chunked && value.as_bytes() == b"chunked")?;
                    fields.chunked = true;
                }
                _ => {}
            }
            fields.rows.push(Header { raw, name, value });
        }
        Ok(fields)
    }

    pub fn host(&self, version: &[u8]) -> Found<()> {
        require(self.hosts <= 1 && (version != b"1.1" || self.hosts == 1))
    }

    pub fn length(&self) -> Found<Option<usize>> {
        self.length
            .as_ref()
            .map(|value| {
                let digits = std::str::from_utf8(value.as_bytes()).map_err(|_| Stop::NotMine)?;
                digits.parse().map_err(|_| Stop::NotMine)
            })
            .transpose()
    }

    pub fn comma<'a>(&'a self, key: &'a [u8]) -> impl Iterator<Item = &'a [u8]> + 'a {
        self.rows
            .iter()
            .filter(move |row| row.name.as_bytes() == key)
            .flat_map(|row| row.value.as_bytes().split(|&b| b == b','))
            .map(grammar::strip)
            .filter(|v| !v.is_empty())
    }

    pub fn contains(&self, key: &[u8], value: &[u8]) -> bool {
        self.comma(key).any(|v| v.eq_ignore_ascii_case(value))
    }

    pub fn remove(&mut self, key: &[u8]) {
        self.rows.retain(|row| row.name.as_bytes() != key);
        if key == b"content-length" {
            self.length = None;
        } else if key == b"transfer-encoding" {
            self.chunked = false;
        }
    }

    pub fn write(&self, out: &mut Vec<u8>) -> Found<()> {
        let mut watch = Watch::default();
        for host in [true, false] {
            for row in &self.rows {
                watch.step()?;
                if (row.name.as_bytes() == b"host") == host {
                    let key = row.raw.as_bytes();
                    let data = row.value.as_bytes();
                    header_line(row.raw.py(), key, data)?;
                    out.extend_from_slice(key);
                    out.extend_from_slice(b": ");
                    out.extend_from_slice(data);
                    out.extend_from_slice(b"\r\n");
                }
            }
        }
        out.extend_from_slice(b"\r\n");
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_lengths() {
        assert_eq!(content_length(b"01, 01"), Some(b"01".as_slice()));
        for invalid in [b"1,01".as_slice(), b"2,", b"+1", b"1234567890123456789"] {
            assert_eq!(content_length(invalid), None);
        }
    }
}
