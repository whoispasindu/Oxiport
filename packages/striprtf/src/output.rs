//! WTF-8 assembly and Phase 2 hex decoding through Python codecs.

use pyo3::exceptions::{PyException, PyLookupError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyString};

use crate::stop::{Found, Stop, Watch};
use crate::tables::Tables;

/// How a hex run's encoding is resolved in Phase 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HexEncoding {
    Initial,
    Charset(String),
    Ansicpg(String),
}

/// One piece produced by Phase 1.
#[derive(Debug, PartialEq, Eq)]
pub enum Piece {
    Text(Vec<u8>),
    Hex { bytes: Vec<u8>, enc_id: usize },
}

/// Output of Phase 1 ready for Phase 2 assembly.
#[derive(Debug)]
pub struct Prepared {
    pub pieces: Vec<Piece>,
    pub encodings: Vec<HexEncoding>,
    pub has_surrogate: bool,
}

/// Appends one Unicode code point (`0..=0x10FFFF`) as WTF-8 bytes; returns true if surrogate.
pub fn push_wtf8(buf: &mut Vec<u8>, code: u32) -> bool {
    if let Some(ch) = char::from_u32(code) {
        let mut encoded = [0u8; 4];
        buf.extend_from_slice(ch.encode_utf8(&mut encoded).as_bytes());
        false
    } else {
        buf.push((0xE0 | ((code >> 12) & 0x0F)) as u8);
        buf.push((0x80 | ((code >> 6) & 0x3F)) as u8);
        buf.push((0x80 | (code & 0x3F)) as u8);
        true
    }
}

/// Decodes hex pieces through Python and builds the final Python string.
pub fn finish_phase2<'py>(
    py: Python<'py>,
    prepared: Prepared,
    tables: &Tables,
    initial_encoding: &Bound<'py, PyString>,
    errors: &Bound<'py, PyString>,
) -> Found<Bound<'py, PyString>> {
    if prepared.pieces.is_empty() {
        return Ok(PyString::new(py, ""));
    }
    if prepared.pieces.len() == 1
        && let Some(Piece::Text(bytes)) = prepared.pieces.first()
    {
        return build_py_string(py, bytes, prepared.has_surrogate);
    }

    let capacity: usize = prepared
        .pieces
        .iter()
        .map(|piece| match piece {
            Piece::Text(bytes) | Piece::Hex { bytes, .. } => bytes.len(),
        })
        .sum();
    let mut out = Vec::with_capacity(capacity);
    let mut decoder = Decoder::new(prepared.encodings, tables, initial_encoding, errors);
    let mut watch = Watch::default();

    for piece in prepared.pieces {
        watch.step()?;
        match piece {
            Piece::Text(bytes) => out.extend_from_slice(&bytes),
            Piece::Hex { bytes, enc_id } => decoder.append_decoded(py, enc_id, &bytes, &mut out)?,
        }
    }
    build_py_string(py, &out, prepared.has_surrogate)
}

fn build_py_string<'py>(
    py: Python<'py>,
    bytes: &[u8],
    has_surrogate: bool,
) -> Found<Bound<'py, PyString>> {
    if !has_surrogate {
        let text = std::str::from_utf8(bytes).map_err(|_| Stop::NotMine)?;
        return Ok(PyString::new(py, text));
    }
    let raw = PyBytes::new(py, bytes);
    let decoded = raw.call_method1(
        pyo3::intern!(py, "decode"),
        (
            pyo3::intern!(py, "utf-8"),
            pyo3::intern!(py, "surrogatepass"),
        ),
    )?;
    decoded
        .cast_into_exact::<PyString>()
        .map_err(|_| Stop::NotMine)
}

struct Decoder<'a, 'py> {
    encodings: Vec<HexEncoding>,
    resolved: Vec<Option<Bound<'py, PyString>>>,
    byte_cache: Vec<Option<Box<[Option<String>]>>>,
    tables: &'a Tables,
    initial: &'a Bound<'py, PyString>,
    errors: &'a Bound<'py, PyString>,
}

impl<'a, 'py> Decoder<'a, 'py> {
    fn new(
        encodings: Vec<HexEncoding>,
        tables: &'a Tables,
        initial: &'a Bound<'py, PyString>,
        errors: &'a Bound<'py, PyString>,
    ) -> Self {
        let len = encodings.len();
        Self {
            encodings,
            resolved: vec![None; len],
            byte_cache: vec![None; len],
            tables,
            initial,
            errors,
        }
    }

    fn append_decoded(
        &mut self,
        py: Python<'py>,
        enc_id: usize,
        bytes: &[u8],
        out: &mut Vec<u8>,
    ) -> Found<()> {
        if bytes.len() == 1
            && let Some(&byte) = bytes.first()
        {
            return self.append_single(py, enc_id, byte, out);
        }
        let enc = self.resolve(py, enc_id)?;
        let decoded = decode_bytes(py, bytes, &enc, self.errors)?;
        out.extend_from_slice(decoded.as_bytes());
        Ok(())
    }

    fn append_single(
        &mut self,
        py: Python<'py>,
        enc_id: usize,
        byte: u8,
        out: &mut Vec<u8>,
    ) -> Found<()> {
        let index = usize::from(byte);
        if let Some(Some(table)) = self.byte_cache.get(enc_id)
            && let Some(Some(cached)) = table.get(index)
        {
            out.extend_from_slice(cached.as_bytes());
            return Ok(());
        }
        let enc = self.resolve(py, enc_id)?;
        let decoded = decode_bytes(py, &[byte], &enc, self.errors)?;
        out.extend_from_slice(decoded.as_bytes());
        if let Some(slot) = self.byte_cache.get_mut(enc_id) {
            let table = slot.get_or_insert_with(|| vec![None; 256].into_boxed_slice());
            if let Some(entry) = table.get_mut(index) {
                *entry = Some(decoded);
            }
        }
        Ok(())
    }

    fn resolve(&mut self, py: Python<'py>, enc_id: usize) -> Found<Bound<'py, PyString>> {
        if let Some(Some(cached)) = self.resolved.get(enc_id) {
            return Ok(cached.clone());
        }
        let spec = self.encodings.get(enc_id).ok_or(Stop::NotMine)?;
        let resolved = match spec {
            HexEncoding::Initial => self.initial.clone(),
            HexEncoding::Charset(name) => PyString::new(py, name),
            HexEncoding::Ansicpg(cp) => {
                let codecs = self.tables.codecs(py);
                match codecs.call_method1(pyo3::intern!(py, "lookup"), (cp.as_str(),)) {
                    Ok(_) => PyString::new(py, cp),
                    Err(err) if err.is_instance_of::<PyLookupError>(py) => {
                        PyString::new(py, "utf8")
                    }
                    Err(err) if err.is_instance_of::<PyException>(py) => {
                        return Err(Stop::NotMine);
                    }
                    Err(err) => return Err(Stop::Raised(err)),
                }
            }
        };
        if let Some(slot) = self.resolved.get_mut(enc_id) {
            *slot = Some(resolved.clone());
        }
        Ok(resolved)
    }
}

fn decode_bytes(
    py: Python<'_>,
    bytes: &[u8],
    encoding: &Bound<'_, PyString>,
    errors: &Bound<'_, PyString>,
) -> Found<String> {
    let raw = PyBytes::new(py, bytes);
    let decoded = match raw.call_method1(pyo3::intern!(py, "decode"), (encoding, errors)) {
        Ok(val) => val,
        Err(err) if err.is_instance_of::<PyException>(py) => return Err(Stop::NotMine),
        Err(err) => return Err(Stop::Raised(err)),
    };
    let text = decoded
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    let cow = text.to_cow().map_err(|_| Stop::NotMine)?;
    Ok(cow.into_owned())
}

#[cfg(test)]
mod tests {
    use super::push_wtf8;

    #[test]
    fn encodes_scalar_and_surrogates() {
        let mut buf = Vec::new();
        assert!(!push_wtf8(&mut buf, 0x41));
        assert!(!push_wtf8(&mut buf, 0x20AC));
        assert!(push_wtf8(&mut buf, 0xD83D));
        assert!(push_wtf8(&mut buf, 0xDE00));
        assert_eq!(
            buf,
            vec![0x41, 0xE2, 0x82, 0xAC, 0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]
        );
    }
}
