//! Decode complete records before handing any of their cells to the sheet.

use crate::sst;
use crate::stop::{Found, Stop, Watch};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyList, PyString};

/// One row or part of one row. MULRK and MULBLANK have consecutive columns.
pub struct Batch<'py> {
    pub cells: Vec<Cell<'py>>,
    pub row: usize,
    pub col: usize,
    pub runs: Option<Bound<'py, PyAny>>,
}

/// One entry for each of the three sheet arrays.
pub struct Cell<'py> {
    pub value: Bound<'py, PyAny>,
    pub kind: u8,
    pub xf: u16,
}

/// Book data used by ordinary cell records.
pub struct Decoder<'py> {
    pub strings: Bound<'py, PyList>,
    pub rich: Bound<'py, PyDict>,
    pub types: Vec<u8>,
    pub version: usize,
    pub formatting: bool,
    pub encoding: Bound<'py, PyAny>,
}

/// Read a fixed number of bytes without trusting the record length.
pub fn field<const N: usize>(data: &[u8], offset: usize) -> Found<[u8; N]> {
    data.get(offset..)
        .and_then(|s| s.first_chunk())
        .copied()
        .ok_or(Stop::NotMine)
}

pub fn short(data: &[u8], offset: usize) -> Found<u16> {
    Ok(u16::from_le_bytes(field(data, offset)?))
}

/// RK stores a signed 30-bit integer or the top bits of a double.
fn rk(data: &[u8]) -> Found<f64> {
    let bits = u32::from_le_bytes(field(data, 0)?);
    let number = if bits & 2 != 0 {
        f64::from((bits as i32) >> 2)
    } else {
        f64::from_bits(u64::from(bits & !3) << 32)
    };
    Ok(if bits & 1 != 0 {
        number / 100.0
    } else {
        number
    })
}

impl<'py> Decoder<'py> {
    fn number(&self, xf: u16, value: f64) -> Found<Cell<'py>> {
        let kind = *self.types.get(usize::from(xf)).ok_or(Stop::NotMine)?;
        Ok(Cell {
            kind,
            xf,
            value: PyFloat::new(self.strings.py(), value).into_any(),
        })
    }

    fn special(&self, xf: u16, value: u8, kind: u8) -> Found<Cell<'py>> {
        let py = self.strings.py();
        let value = match kind {
            1 | 6 => PyString::new(py, "").into_any(),
            4 | 5 => value
                .into_pyobject(py)
                .map_err(|_| Stop::NotMine)?
                .into_any(),
            _ => return Err(Stop::NotMine),
        };
        Ok(Cell { kind, xf, value })
    }

    fn formula(&self, xf: u16, data: &[u8]) -> Found<Cell<'py>> {
        if self.version < 30 || data.len() < 16 {
            return Err(Stop::NotMine);
        }
        let result = field::<8>(data, 6)?;
        let [flag, _, value, _, _, _, hi, lo] = result;
        if (hi, lo) != (255, 255) {
            return self.number(xf, f64::from_le_bytes(result));
        }
        match flag {
            1 => self.special(xf, value, 4),
            2 => self.special(xf, value, 5),
            3 => self.special(xf, 0, 1),
            _ => Err(Stop::NotMine),
        }
    }

    fn label(&self, xf: u16, data: &[u8], watch: &mut Watch) -> Found<Cell<'py>> {
        let n = usize::from(short(data, 6)?);
        let py = self.strings.py();
        let mut text = String::new();
        if self.version >= 80 && n != 0 {
            let [flags] = field(data, 8)?;
            if flags & !13 != 0 {
                return Err(Stop::NotMine);
            }
            let offset = match flags & 12 {
                0 => 9,
                4 => 13,
                8 => 11,
                _ => 15,
            };
            let size = n.saturating_mul(1 + usize::from(flags & 1));
            let raw = data
                .get(offset..)
                .and_then(|s| s.get(..size))
                .ok_or(Stop::NotMine)?;
            sst::append(&mut text, raw, flags & 1 != 0, watch)?;
        } else if self.version < 80 {
            let enc = self
                .encoding
                .cast_exact::<PyString>()
                .map_err(|_| Stop::NotMine)?;
            let raw = data
                .get(8..)
                .and_then(|s| s.get(..n))
                .ok_or(Stop::NotMine)?;
            let name = enc.to_cow().map_err(|_| Stop::NotMine)?;
            if !matches!(name.as_ref(), "latin1" | "iso-8859-1" | "latin_1")
                && (!raw.is_ascii()
                    || !matches!(name.as_ref(), "cp1252" | "ascii" | "utf_8" | "utf-8"))
            {
                return Err(Stop::NotMine);
            }
            sst::append(&mut text, raw, false, watch)?;
        }
        Ok(Cell {
            xf,
            kind: 1,
            value: PyString::new(py, &text).into_any(),
        })
    }

    fn shared(&self, xf: u16, data: &[u8], batch: &mut Batch<'py>) -> Found<Cell<'py>> {
        let index = u32::from_le_bytes(field(data, 6)?) as usize;
        if data.len() != 10 || index >= self.strings.len() {
            return Err(Stop::NotMine);
        }
        let value = self.strings.get_item(index)?;
        if !value.is_exact_instance_of::<PyString>() {
            return Err(Stop::NotMine);
        }
        if self.formatting
            && !self.rich.is_empty()
            && let Some(runs) = self.rich.get_item(index)?
        {
            let list = runs.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
            if !list.is_empty() {
                batch.runs = Some(runs);
            }
        }
        Ok(Cell { kind: 1, xf, value })
    }

    fn multiple(&self, code: u16, data: &[u8], batch: &mut Batch<'py>) -> Found<()> {
        let width = if code == 0xbd { 6 } else { 2 };
        let end = data.len().checked_sub(2).ok_or(Stop::NotMine)?;
        let last = usize::from(short(data, end)?);
        let body = data.get(4..end).ok_or(Stop::NotMine)?;
        let count = last
            .checked_sub(batch.col)
            .and_then(|n| n.checked_add(1))
            .ok_or(Stop::NotMine)?;
        if last >= 256 || count.checked_mul(width) != Some(body.len()) {
            return Err(Stop::NotMine);
        }
        for item in body.chunks_exact(width) {
            let xf = short(item, 0)?;
            self.check_xf(xf)?;
            batch.cells.push(if code == 0xbd {
                self.number(xf, rk(item.get(2..).ok_or(Stop::NotMine)?)?)?
            } else {
                self.special(xf, 0, 6)?
            });
        }
        Ok(())
    }

    fn check_xf(&self, xf: u16) -> Found<()> {
        if self.formatting && xf > i16::MAX as u16 {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    fn place(&self, data: &[u8], batch: &mut Batch<'py>) -> Found<()> {
        batch.row = usize::from(short(data, 0)?);
        batch.col = usize::from(short(data, 2)?);
        batch.cells.clear();
        batch.runs = None;
        if batch.col >= 256 || (self.version < 80 && batch.row >= 16384) {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    /// Whether the text of this formula is in a record of its own.
    pub fn has_text(code: u16, data: &[u8]) -> bool {
        matches!(code, 0x06 | 0x206 | 0x406)
            && data.len() >= 16
            && data.get(6) == Some(&0)
            && data.get(12..14) == Some(&[255, 255])
    }

    /// A formula whose text is complete in the STRING record. Continued text goes back to Python.
    pub fn text_formula(
        &self,
        data: &[u8],
        text: &[u8],
        batch: &mut Batch<'py>,
        watch: &mut Watch,
    ) -> Found<()> {
        self.place(data, batch)?;
        let xf = short(data, 4)?;
        self.check_xf(xf)?;
        let count = usize::from(short(text, 0)?);
        let [flag] = field(text, 2)?;
        if self.version < 80 {
            return Err(Stop::NotMine);
        }
        let mut made = String::new();
        sst::append(
            &mut made,
            text.get(3..).ok_or(Stop::NotMine)?,
            flag & 1 != 0,
            watch,
        )?;
        if made.chars().count() != count {
            return Err(Stop::NotMine);
        }
        batch.cells.push(Cell {
            xf,
            kind: 1,
            value: PyString::new(self.strings.py(), &made).into_any(),
        });
        Ok(())
    }

    /// A rejected record is read again in full by the Python loop.
    pub fn decode(
        &self,
        code: u16,
        data: &[u8],
        batch: &mut Batch<'py>,
        watch: &mut Watch,
    ) -> Found<()> {
        self.place(data, batch)?;
        if matches!(code, 0xbd | 0xbe) {
            return self.multiple(code, data, batch);
        }
        let xf = short(data, 4)?;
        self.check_xf(xf)?;
        let cell = match code {
            0x203 => self.number(xf, f64::from_le_bytes(field(data, 6)?))?,
            0x27e => self.number(xf, rk(data.get(6..).ok_or(Stop::NotMine)?)?)?,
            0xfd => self.shared(xf, data, batch)?,
            0x204 => self.label(xf, data, watch)?,
            0x205 => {
                let [value, err] = field(data, 6)?;
                if err > 1 {
                    return Err(Stop::NotMine);
                }
                self.special(xf, value, if err == 0 { 4 } else { 5 })?
            }
            0x201 => self.special(xf, 0, 6)?,
            0x06 | 0x206 | 0x406 => self.formula(xf, data)?,
            _ => return Err(Stop::NotMine),
        };
        batch.cells.push(cell);
        Ok(())
    }
}
