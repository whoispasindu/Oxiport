//! Fast streaming HPACK header encoding for `Encoder.encode`.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyIterator, PyList, PyString, PyTuple};

use crate::encode_table::{EncodeTable, Match};
use crate::huffman;
use crate::integer;
use crate::names::{DETACH_BYTES, Names, instance_dict};
use crate::stop::{Found, Stop, Watch};

struct ParsedHeader<'py> {
    name: Bound<'py, PyBytes>,
    value: Bound<'py, PyBytes>,
    sensitive: bool,
}

struct BlockWriter {
    out: Vec<u8>,
    huff_buf: Vec<u8>,
    use_huffman: bool,
    watch: Watch,
}

impl BlockWriter {
    fn new(use_huffman: bool) -> Self {
        Self {
            out: Vec::new(),
            huff_buf: Vec::new(),
            use_huffman,
            watch: Watch::default(),
        }
    }

    fn encode_one<'py>(
        &mut self,
        py: Python<'py>,
        names: &Names,
        table: &mut EncodeTable<'py>,
        header: ParsedHeader<'py>,
    ) -> Found<bool> {
        let found = match table.search(names, &header.name, &header.value) {
            Ok(found) => found,
            Err(Stop::NotMine) => return Ok(false),
            Err(Stop::Raised(err)) => return Err(Stop::Raised(err)),
        };
        match found {
            Match::Indexed(index) => integer::encode(index, 7, 0x80, &mut self.out),
            Match::Name(index, matched_name) => {
                if !header.sensitive && !try_add(table, matched_name, header.value.clone())? {
                    return Ok(false);
                }
                if header.sensitive {
                    integer::encode(index, 4, 0x10, &mut self.out);
                } else {
                    integer::encode(index, 6, 0x40, &mut self.out);
                }
                self.encode_string(py, header.value.as_bytes())?;
            }
            Match::None => {
                if !header.sensitive && !try_add(table, header.name.clone(), header.value.clone())?
                {
                    return Ok(false);
                }
                self.out.push(if header.sensitive { 0x10 } else { 0x40 });
                self.encode_string(py, header.name.as_bytes())?;
                self.encode_string(py, header.value.as_bytes())?;
            }
        }
        Ok(true)
    }

    fn encode_string(&mut self, py: Python<'_>, data: &[u8]) -> Found<()> {
        if self.use_huffman {
            self.huff_buf.clear();
            if data.len() > DETACH_BYTES {
                py.detach(|| huffman::encode_watched(data, &mut self.huff_buf, &mut self.watch))?;
            } else {
                huffman::encode(data, &mut self.huff_buf);
            }
            integer::encode(self.huff_buf.len(), 7, 0x80, &mut self.out);
            self.out.extend_from_slice(&self.huff_buf);
        } else {
            integer::encode(data.len(), 7, 0x00, &mut self.out);
            self.out.extend_from_slice(data);
        }
        Ok(())
    }
}

/// Encodes headers from `headers_iter`, handing back any unhandled tail.
pub fn run<'py>(
    names: &Names,
    me: &Bound<'py, PyAny>,
    headers_iter: &Bound<'py, PyAny>,
    huffman_flag: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyTuple>> {
    let py = me.py();
    let (ht, coder) = read_encoder(names, me)?;
    let use_huffman = huffman_flag
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    names.check_huffman_coder(&coder)?;
    let mut table = EncodeTable::open(names, &ht)?;
    let mut iterator = PyIterator::from_object(headers_iter)?;
    let plain_iter = names.is_plain_iter(headers_iter);
    let mut writer = BlockWriter::new(use_huffman);
    while let Some(header) = iterator.next().transpose()? {
        writer.watch.step()?;
        if !plain_iter && !recheck_state(names, me, &mut table)? {
            return finish_partial(py, names, &writer.out, header, headers_iter);
        }
        let Some(parsed) = parse_header(py, names, &header)? else {
            return finish_partial(py, names, &writer.out, header, headers_iter);
        };
        if !writer.encode_one(py, names, &mut table, parsed)? {
            return finish_partial(py, names, &writer.out, header, headers_iter);
        }
    }
    let block = PyBytes::new(py, &writer.out);
    Ok(PyTuple::new(
        py,
        [block.into_any(), py.None().into_bound(py)],
    )?)
}

fn try_add<'py>(
    table: &mut EncodeTable<'py>,
    name: Bound<'py, PyBytes>,
    value: Bound<'py, PyBytes>,
) -> Found<bool> {
    match table.add(name, value) {
        Ok(()) => Ok(true),
        Err(Stop::NotMine) => Ok(false),
        Err(Stop::Raised(err)) => Err(Stop::Raised(err)),
    }
}

fn read_encoder<'py>(
    names: &Names,
    me: &Bound<'py, PyAny>,
) -> Found<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
    let py = me.py();
    if !me.get_type().is(&names.encoder) {
        return Err(Stop::NotMine);
    }
    let dict = instance_dict(me, 3)?;
    let ht = dict
        .get_item(pyo3::intern!(py, "header_table"))?
        .ok_or(Stop::NotMine)?;
    let coder = dict
        .get_item(pyo3::intern!(py, "huffman_coder"))?
        .ok_or(Stop::NotMine)?;
    let _changes = dict
        .get_item(pyo3::intern!(py, "table_size_changes"))?
        .ok_or(Stop::NotMine)?;
    Ok((ht, coder))
}

/// Whether a header source, which can be a program's own generator, left an encoder that Rust can still use.
fn recheck_state<'py>(
    names: &Names,
    me: &Bound<'py, PyAny>,
    table: &mut EncodeTable<'py>,
) -> Found<bool> {
    let (ht, coder) = match read_encoder(names, me) {
        Ok(pair) => pair,
        Err(Stop::NotMine) => return Ok(false),
        Err(Stop::Raised(err)) => return Err(Stop::Raised(err)),
    };
    match names.check_huffman_coder(&coder) {
        Ok(()) => {}
        Err(Stop::NotMine) => return Ok(false),
        Err(Stop::Raised(err)) => return Err(Stop::Raised(err)),
    }
    match table.sync(names, &ht) {
        Ok(()) => Ok(true),
        Err(Stop::NotMine) => Ok(false),
        Err(Stop::Raised(err)) => Err(Stop::Raised(err)),
    }
}

fn finish_partial<'py>(
    py: Python<'py>,
    names: &Names,
    out: &[u8],
    header: Bound<'py, PyAny>,
    headers_iter: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyTuple>> {
    let first = PyTuple::new(py, [header])?;
    let rest = names.chain.bind(py).call1((first, headers_iter))?;
    let block = PyBytes::new(py, out);
    Ok(PyTuple::new(py, [block.into_any(), rest])?)
}

fn parse_header<'py>(
    py: Python<'py>,
    names: &Names,
    header: &Bound<'py, PyAny>,
) -> Found<Option<ParsedHeader<'py>>> {
    let kind = header.get_type();
    let (raw_name, raw_value, sensitive) =
        if kind.is(&names.header_tuple) || kind.is(&names.never_indexed) {
            let tup = header.cast::<PyTuple>().map_err(|_| Stop::NotMine)?;
            if tup.len() != 2 {
                return Ok(None);
            }
            (
                tup.get_item(0)?,
                tup.get_item(1)?,
                kind.is(&names.never_indexed),
            )
        } else if let Ok(tup) = header.cast_exact::<PyTuple>() {
            let Some(sensitive) = parse_sensitive(tup.len(), || tup.get_item(2))? else {
                return Ok(None);
            };
            (tup.get_item(0)?, tup.get_item(1)?, sensitive)
        } else if let Ok(list) = header.cast_exact::<PyList>() {
            let Some(sensitive) = parse_sensitive(list.len(), || list.get_item(2))? else {
                return Ok(None);
            };
            (list.get_item(0)?, list.get_item(1)?, sensitive)
        } else {
            return Ok(None);
        };
    let Some(name) = to_bytes(py, &raw_name) else {
        return Ok(None);
    };
    let Some(value) = to_bytes(py, &raw_value) else {
        return Ok(None);
    };
    Ok(Some(ParsedHeader {
        name,
        value,
        sensitive,
    }))
}

fn parse_sensitive<'py>(
    len: usize,
    third: impl FnOnce() -> PyResult<Bound<'py, PyAny>>,
) -> Found<Option<bool>> {
    match len {
        2 => Ok(Some(false)),
        3 => {
            let item = third()?;
            if item.is_none() {
                Ok(Some(false))
            } else if let Ok(flag) = item.cast_exact::<PyBool>() {
                Ok(Some(flag.is_true()))
            } else {
                Ok(None)
            }
        }
        _ => Ok(None),
    }
}

fn to_bytes<'py>(py: Python<'py>, obj: &Bound<'py, PyAny>) -> Option<Bound<'py, PyBytes>> {
    if let Ok(bytes) = obj.cast_exact::<PyBytes>() {
        return Some(bytes.clone());
    }
    let text = obj.cast_exact::<PyString>().ok()?;
    let cow = text.to_cow().ok()?;
    Some(PyBytes::new(py, cow.as_bytes()))
}
