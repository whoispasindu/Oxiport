//! Read consecutive records from the workbook. Stop at the first unsupported one.

use crate::guard::Guard;
use crate::records::{Batch, Decoder};
use crate::rows::{self, Rows};
use crate::stop::{Found, Stop, Watch};
use pyo3::PyTypeInfo;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyInt, PyList, PySlice};

pub fn attribute<'py, T: PyTypeInfo>(obj: &Bound<'py, PyAny>, name: &str) -> Found<Bound<'py, T>> {
    obj.getattr(name)
        .map_err(|_| Stop::NotMine)?
        .cast_into_exact::<T>()
        .map_err(|_| Stop::NotMine)
}

fn index(value: &Bound<'_, PyAny>) -> Found<usize> {
    value
        .cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract()
        .map_err(|_| Stop::NotMine)
}

pub fn integer(obj: &Bound<'_, PyAny>, name: &str) -> Found<usize> {
    index(&obj.getattr(name).map_err(|_| Stop::NotMine)?)
}

fn flag(sheet: &Bound<'_, PyAny>, name: &str) -> Found<bool> {
    let value = sheet.getattr(name).map_err(|_| Stop::NotMine)?;
    if value.is_exact_instance_of::<PyBool>() {
        return Ok(value.is_truthy()?);
    }
    Ok(index(&value)? != 0)
}

fn types(sheet: &Bound<'_, PyAny>) -> Found<Vec<u8>> {
    let map: Bound<'_, PyDict> = attribute(sheet, "_xf_index_to_xl_type_map")?;
    if map.len() > 65536 {
        return Err(Stop::NotMine);
    }
    let mut result = vec![0; map.len()];
    let mut watch = Watch::default();
    for (key, value) in map.iter() {
        watch.step()?;
        let slot = result.get_mut(index(&key)?).ok_or(Stop::NotMine)?;
        *slot = u8::try_from(index(&value)?).map_err(|_| Stop::NotMine)?;
    }
    Ok(result)
}

/// Copy only this sheet's part of an mmap, once per sheet read.
fn source<'py>(
    guard: &Guard,
    book: &Bound<'py, PyAny>,
    mapped: &Bound<'py, PyList>,
    start: usize,
) -> Found<(Bound<'py, PyBytes>, usize)> {
    let mem = book.getattr("mem")?;
    if let Ok(bytes) = mem.cast_exact::<PyBytes>() {
        return Ok((bytes.clone(), 0));
    }
    if !mem.get_type().is(&guard.mmap) {
        return Err(Stop::NotMine);
    }
    if mapped.is_empty() {
        let mut end = mem.len().map_err(|_| Stop::NotMine)?;
        let offsets: Bound<'_, PyList> = attribute(book, "_sh_abs_posn")?;
        let mut watch = Watch::default();
        for value in offsets.iter() {
            watch.step()?;
            let pos = index(&value)?;
            if pos > start {
                end = end.min(pos);
            }
        }
        let span = PySlice::new(
            book.py(),
            isize::try_from(start).map_err(|_| Stop::NotMine)?,
            end as isize,
            1,
        );
        let bytes = mem.get_item(span).map_err(|_| Stop::NotMine)?;
        mapped.append(&mem)?;
        mapped.append(start)?;
        mapped.append(bytes)?;
    }
    if mapped.len() != 3 || !mapped.get_item(0)?.is(&mem) {
        return Err(Stop::NotMine);
    }
    Ok((
        mapped
            .get_item(2)?
            .cast_into_exact::<PyBytes>()
            .map_err(|_| Stop::NotMine)?,
        index(&mapped.get_item(1)?)?,
    ))
}

/// The code and the contents of the next record, and what follows it.
fn split(bytes: &[u8]) -> Option<(u16, &[u8], &[u8])> {
    let (&[a, b, c, d], tail) = bytes.split_first_chunk::<4>()?;
    let size = usize::from(u16::from_le_bytes([c, d]));
    let (data, rest) = tail.split_at_checked(size)?;
    Some((u16::from_le_bytes([a, b]), data, rest))
}

struct Reader<'a, 'py> {
    guard: &'a Guard,
    decoder: Decoder<'py>,
    rows: Rows<'py>,
    info: Bound<'py, PyDict>,
    shared: &'a Bound<'py, PyDict>,
    batch: Batch<'py>,
    watch: Watch,
}

impl Reader<'_, '_> {
    fn record(&mut self, code: u16, data: &[u8]) -> Found<()> {
        match code {
            0x208 | 0x201 | 0xbe if !self.decoder.formatting => Ok(()),
            0x208 => rows::row_info(
                self.guard,
                self.shared,
                &self.info,
                data,
                self.decoder.version,
            ),
            0x203 | 0x204 | 0x205 | 0xfd | 0xbd | 0xbe | 0x201 | 0x27e | 6 | 0x206 | 0x406 => {
                self.decoder
                    .decode(code, data, &mut self.batch, &mut self.watch)?;
                self.rows.put(&mut self.batch, &mut self.watch)
            }
            _ if !self.guard.opcodes.contains(&code) => Ok(()),
            _ => Err(Stop::NotMine),
        }
    }

    /// Reads the STRING record of a formula too. A shared formula or an array may come before it.
    fn text_formula<'a>(&mut self, data: &[u8], rest: &'a [u8]) -> Found<(usize, &'a [u8])> {
        let (mut code, mut text, mut rest) = split(rest).ok_or(Stop::NotMine)?;
        let mut count = 2;
        if matches!(code, 0x4bc | 0x221 | 0x236 | 0x21 | 0x36 | 0x37) && text.len() >= 14 {
            (code, text, rest) = split(rest).ok_or(Stop::NotMine)?;
            count = 3;
        }
        if !matches!(code, 0x207 | 0x07) {
            return Err(Stop::NotMine);
        }
        self.decoder
            .text_formula(data, text, &mut self.batch, &mut self.watch)?;
        self.rows.put(&mut self.batch, &mut self.watch)?;
        Ok((count, rest))
    }

    fn run(&mut self, mut bytes: &[u8]) -> Found<(usize, usize)> {
        let start = bytes.len();
        let mut done = 0usize;
        while let Some((code, data, rest)) = split(bytes) {
            self.watch.step()?;
            let read = if Decoder::has_text(code, data) {
                self.text_formula(data, rest)
            } else {
                self.record(code, data).map(|()| (1, rest))
            };
            match read {
                Ok((count, rest)) => {
                    done = done.saturating_add(count);
                    bytes = rest;
                }
                Err(Stop::NotMine) => break,
                Err(error) => return Err(error),
            }
        }
        if done == 0 {
            return Err(Stop::NotMine);
        }
        Ok((done, start.saturating_sub(bytes.len())))
    }
}

fn decoder<'py>(sheet: &Bound<'py, PyAny>, book: &Bound<'py, PyAny>) -> Found<Decoder<'py>> {
    let version = integer(sheet, "biff_version")?;
    if integer(sheet, "verbosity")? != 0
        || integer(sheet, "utter_max_cols")? != 256
        || integer(sheet, "utter_max_rows")? != if version >= 80 { 65536 } else { 16384 }
    {
        return Err(Stop::NotMine);
    }
    Ok(Decoder {
        strings: attribute(book, "_sharedstrings")?,
        rich: attribute(book, "_rich_text_runlist_map")?,
        types: types(sheet)?,
        version,
        formatting: flag(sheet, "formatting_info")?,
        encoding: book.getattr("encoding")?,
    })
}

/// Include the record whose header the Python dispatcher has already read.
pub fn read<'py>(
    guard: &Guard,
    sheet: &Bound<'py, PyAny>,
    book: &Bound<'py, PyAny>,
    length: &Bound<'py, PyAny>,
    shared: &Bound<'py, PyDict>,
    mapped: &Bound<'py, PyList>,
    methods: (&Bound<'py, PyAny>, &Bound<'py, PyAny>),
) -> Found<usize> {
    let ragged = flag(sheet, "ragged_rows")?;
    guard.method(
        sheet,
        methods.0,
        if ragged {
            "put_cell_ragged"
        } else {
            "put_cell_unragged"
        },
    )?;
    guard.method(book, methods.1, "get_record_parts")?;
    let start = integer(book, "_position")?
        .checked_sub(index(length)?)
        .and_then(|n| n.checked_sub(4))
        .ok_or(Stop::NotMine)?;
    let (mem, base) = source(guard, book, mapped, start)?;
    let bytes = mem
        .as_bytes()
        .get(start.checked_sub(base).ok_or(Stop::NotMine)?..)
        .ok_or(Stop::NotMine)?;
    let decoder = decoder(sheet, book)?;
    let mut reader = Reader {
        guard,
        rows: Rows::new(guard, sheet, ragged, decoder.formatting)?,
        decoder,
        shared,
        info: attribute(sheet, "rowinfo_map")?,
        batch: Batch {
            cells: Vec::new(),
            row: 0,
            col: 0,
            runs: None,
        },
        watch: Watch::default(),
    };
    let (count, used) = reader.run(bytes)?;
    reader.rows.finish(sheet)?;
    book.setattr("_position", start.saturating_add(used))?;
    Ok(count)
}
