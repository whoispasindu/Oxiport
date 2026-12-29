//! Fast HPACK header block decoding for `Decoder.decode`.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyList, PyString};

use crate::huffman_decode;
use crate::integer;
use crate::names::{DETACH_BYTES, Names, entry_size, exact_i64, instance_dict};
use crate::stop::{Found, Stop, Watch};
use crate::table::DecodeTable;

struct DecodedHeader<'py> {
    never_indexed: bool,
    name: Bound<'py, PyBytes>,
    value: Bound<'py, PyBytes>,
}

/// Decodes a complete header block and commits table updates only on success.
pub fn run<'py>(
    names: &Names,
    me: &Bound<'py, PyAny>,
    data: &Bound<'py, PyAny>,
    raw: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyList>> {
    let py = me.py();
    let (ht, max_list, max_table) = read_decoder(names, me)?;
    let bytes = data
        .cast_exact::<PyBytes>()
        .map_err(|_| Stop::NotMine)?
        .as_bytes();
    let raw = raw
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    let mut table = DecodeTable::open(names, &ht)?;
    let headers = decode_block(py, names, &mut table, bytes, max_list, max_table)?;
    if table.maxsize() > max_table {
        return Err(Stop::NotMine);
    }
    let result = build_list(py, names, &headers, raw)?;
    table.commit()?;
    Ok(result)
}

fn decode_block<'py>(
    py: Python<'py>,
    names: &Names,
    table: &mut DecodeTable<'py>,
    bytes: &[u8],
    max_list: i64,
    max_table: i64,
) -> Found<Vec<DecodedHeader<'py>>> {
    let mut headers = Vec::new();
    let mut inflated = 0i64;
    let mut pos = 0usize;
    let mut watch = Watch::default();
    while pos < bytes.len() {
        watch.step()?;
        let slice = bytes.get(pos..).ok_or(Stop::NotMine)?;
        let (header, consumed) = decode_item(
            py,
            names,
            table,
            slice,
            !headers.is_empty(),
            max_table,
            &mut watch,
        )?;
        pos = pos.checked_add(consumed).ok_or(Stop::NotMine)?;
        if let Some(header) = header {
            let size = entry_size(header.name.as_bytes().len(), header.value.as_bytes().len())?;
            inflated = inflated.checked_add(size).ok_or(Stop::NotMine)?;
            if inflated > max_list {
                return Err(Stop::NotMine);
            }
            headers.push(header);
        }
    }
    Ok(headers)
}

fn read_decoder<'py>(
    names: &Names,
    me: &Bound<'py, PyAny>,
) -> Found<(Bound<'py, PyAny>, i64, i64)> {
    let py = me.py();
    if !me.get_type().is(&names.decoder) {
        return Err(Stop::NotMine);
    }
    let dict = instance_dict(me, 3)?;
    let ht = dict
        .get_item(pyo3::intern!(py, "header_table"))?
        .ok_or(Stop::NotMine)?;
    let max_list = exact_i64(
        &dict
            .get_item(pyo3::intern!(py, "max_header_list_size"))?
            .ok_or(Stop::NotMine)?,
    )?;
    let max_table = exact_i64(
        &dict
            .get_item(pyo3::intern!(py, "max_allowed_table_size"))?
            .ok_or(Stop::NotMine)?,
    )?;
    Ok((ht, max_list, max_table))
}

fn decode_item<'py>(
    py: Python<'py>,
    names: &Names,
    table: &mut DecodeTable<'py>,
    slice: &[u8],
    seen_header: bool,
    max_table: i64,
    watch: &mut Watch,
) -> Found<(Option<DecodedHeader<'py>>, usize)> {
    let first = *slice.first().ok_or(Stop::NotMine)?;
    if first & 0x80 != 0 {
        let (index, consumed) = integer::decode(slice, 7).ok_or(Stop::NotMine)?;
        let (name, value) = table.get_by_index(names, index)?;
        return Ok((
            Some(DecodedHeader {
                never_indexed: false,
                name,
                value,
            }),
            consumed,
        ));
    }
    if first & 0x40 != 0 {
        let (header, consumed) = decode_literal(py, names, table, slice, true, watch)?;
        return Ok((Some(header), consumed));
    }
    if first & 0x20 != 0 {
        if seen_header {
            return Err(Stop::NotMine);
        }
        let (new_size, consumed) = integer::decode(slice, 5).ok_or(Stop::NotMine)?;
        let new_size = i64::try_from(new_size).map_err(|_| Stop::NotMine)?;
        if new_size > max_table {
            return Err(Stop::NotMine);
        }
        table.resize(new_size)?;
        return Ok((None, consumed));
    }
    let (header, consumed) = decode_literal(py, names, table, slice, false, watch)?;
    Ok((Some(header), consumed))
}

fn decode_literal<'py>(
    py: Python<'py>,
    names: &Names,
    table: &mut DecodeTable<'py>,
    slice: &[u8],
    should_index: bool,
    watch: &mut Watch,
) -> Found<(DecodedHeader<'py>, usize)> {
    let first = *slice.first().ok_or(Stop::NotMine)?;
    let (indexed_name, prefix_bits, never_indexed) = if should_index {
        (first & 0x3F, 6u8, false)
    } else {
        (first & 0x0F, 4u8, first & 0x10 != 0)
    };
    let (name, name_consumed) = if indexed_name != 0 {
        let (index, consumed) = integer::decode(slice, prefix_bits).ok_or(Stop::NotMine)?;
        let (name, _) = table.get_by_index(names, index)?;
        (name, consumed)
    } else {
        let rest = slice.get(1..).ok_or(Stop::NotMine)?;
        let (name, consumed) = decode_string(py, rest, watch)?;
        (name, consumed.checked_add(1).ok_or(Stop::NotMine)?)
    };
    let val_slice = slice.get(name_consumed..).ok_or(Stop::NotMine)?;
    let (value, val_consumed) = decode_string(py, val_slice, watch)?;
    let total = name_consumed
        .checked_add(val_consumed)
        .ok_or(Stop::NotMine)?;
    if should_index {
        table.add(name.clone(), value.clone())?;
    }
    Ok((
        DecodedHeader {
            never_indexed,
            name,
            value,
        },
        total,
    ))
}

fn decode_string<'py>(
    py: Python<'py>,
    slice: &[u8],
    watch: &mut Watch,
) -> Found<(Bound<'py, PyBytes>, usize)> {
    let first = *slice.first().ok_or(Stop::NotMine)?;
    let (len, int_len) = integer::decode(slice, 7).ok_or(Stop::NotMine)?;
    let len = usize::try_from(len).map_err(|_| Stop::NotMine)?;
    let end = int_len.checked_add(len).ok_or(Stop::NotMine)?;
    let raw = slice.get(int_len..end).ok_or(Stop::NotMine)?;
    let bytes = if first & 0x80 != 0 {
        let decoded = if raw.len() > DETACH_BYTES {
            py.detach(|| huffman_decode::decode_watched(raw, watch))?
        } else {
            huffman_decode::decode(raw)
        }
        .ok_or(Stop::NotMine)?;
        PyBytes::new(py, &decoded)
    } else {
        PyBytes::new(py, raw)
    };
    Ok((bytes, end))
}

fn build_list<'py>(
    py: Python<'py>,
    names: &Names,
    headers: &[DecodedHeader<'py>],
    raw: bool,
) -> Found<Bound<'py, PyList>> {
    let mut items = Vec::with_capacity(headers.len());
    for header in headers {
        let (name_obj, value_obj) = if raw {
            (
                header.name.clone().into_any(),
                header.value.clone().into_any(),
            )
        } else {
            let name = std::str::from_utf8(header.name.as_bytes()).map_err(|_| Stop::NotMine)?;
            let value = std::str::from_utf8(header.value.as_bytes()).map_err(|_| Stop::NotMine)?;
            (
                PyString::new(py, name).into_any(),
                PyString::new(py, value).into_any(),
            )
        };
        items.push(names.make_header(py, header.never_indexed, name_obj, value_obj)?);
    }
    Ok(PyList::new(py, items)?)
}
