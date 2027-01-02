//! LZW stream decoder matching `LzwCodec.decode`.

use crate::stop::{Found, Stop, Watch};

const CLEAR_TABLE_MARKER: usize = 256;
const EOD_MARKER: usize = 257;
const FIRST_DYNAMIC_CODE: usize = 258;
const MAX_CODE_VALUE: usize = 4095;
const TABLE_SIZE: usize = 4096;
const NO_PREFIX: u16 = u16::MAX;

#[derive(Clone, Copy)]
struct Entry {
    prefix: u16,
    byte: u8,
    first: u8,
    len: u16,
}

impl Entry {
    const EMPTY: Self = Self {
        prefix: NO_PREFIX,
        byte: 0,
        first: 0,
        len: 0,
    };
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bits: u32,
    buf: u64,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            bits: 0,
            buf: 0,
        }
    }

    fn next_code(&mut self, width: u32) -> usize {
        while self.bits < width {
            let Some(&byte) = self.data.get(self.pos) else {
                return EOD_MARKER;
            };
            self.pos += 1;
            self.buf = (self.buf << 8) | u64::from(byte);
            self.bits += 8;
        }
        self.bits -= width;
        let mask = (1u64 << width) - 1;
        let code = ((self.buf >> self.bits) & mask) as usize;
        self.buf &= 0xFFFFF;
        code
    }
}

struct Table {
    entries: [Entry; TABLE_SIZE],
    next: usize,
    width: u32,
}

impl Table {
    fn new() -> Self {
        let mut entries = [Entry::EMPTY; TABLE_SIZE];
        for (i, slot) in entries.iter_mut().take(CLEAR_TABLE_MARKER).enumerate() {
            let byte = i as u8;
            *slot = Entry {
                prefix: NO_PREFIX,
                byte,
                first: byte,
                len: 1,
            };
        }
        Self {
            entries,
            next: FIRST_DYNAMIC_CODE,
            width: 9,
        }
    }

    fn reset(&mut self) {
        self.next = FIRST_DYNAMIC_CODE;
        self.width = 9;
    }

    fn emit(&self, code: usize, out: &mut Vec<u8>, limit: usize) -> Found<u8> {
        let entry = self.entries.get(code).ok_or(Stop::NotMine)?;
        let len = usize::from(entry.len);
        if len == 0 || out.len().checked_add(len).is_none_or(|total| total > limit) {
            return Err(Stop::NotMine);
        }
        let start = out.len();
        out.resize(start + len, 0);
        let mut cur = code;
        for slot in out.get_mut(start..).ok_or(Stop::NotMine)?.iter_mut().rev() {
            let node = self.entries.get(cur).ok_or(Stop::NotMine)?;
            *slot = node.byte;
            cur = usize::from(node.prefix);
        }
        Ok(entry.first)
    }

    fn add(&mut self, prefix: usize, byte: u8) -> Found<()> {
        if self.next > MAX_CODE_VALUE {
            return Err(Stop::NotMine);
        }
        let prev = *self.entries.get(prefix).ok_or(Stop::NotMine)?;
        let len = prev.len.checked_add(1).ok_or(Stop::NotMine)?;
        let prefix_u16 = u16::try_from(prefix).map_err(|_| Stop::NotMine)?;
        let slot = self.entries.get_mut(self.next).ok_or(Stop::NotMine)?;
        *slot = Entry {
            prefix: prefix_u16,
            byte,
            first: prev.first,
            len,
        };
        self.next += 1;
        if self.next == 511 {
            self.width = 10;
        } else if self.next == 1023 {
            self.width = 11;
        } else if self.next == 2047 {
            self.width = 12;
        }
        Ok(())
    }
}

/// Decodes PDF LZW-compressed bytes up to `limit`, declining on warnings, errors or overflow.
pub fn decode(data: &[u8], limit: usize, watch: &mut Watch) -> Found<Vec<u8>> {
    let mut reader = BitReader::new(data);
    let mut table = Table::new();
    let mut out = Vec::new();
    let mut old_code = CLEAR_TABLE_MARKER;
    loop {
        watch.step()?;
        let code = reader.next_code(table.width);
        if code == EOD_MARKER {
            break;
        }
        if code == CLEAR_TABLE_MARKER {
            table.reset();
            let next = reader.next_code(table.width);
            if next == EOD_MARKER {
                break;
            }
            if next == CLEAR_TABLE_MARKER {
                old_code = CLEAR_TABLE_MARKER;
                continue;
            }
            if next > CLEAR_TABLE_MARKER {
                return Err(Stop::NotMine);
            }
            table.emit(next, &mut out, limit)?;
            old_code = next;
        } else if code < table.next {
            let first = table.emit(code, &mut out, limit)?;
            if old_code != CLEAR_TABLE_MARKER {
                table.add(old_code, first)?;
            }
            old_code = code;
        } else if code == table.next && old_code != CLEAR_TABLE_MARKER {
            let first = table.emit(old_code, &mut out, limit)?;
            if out.len().checked_add(1).is_none_or(|total| total > limit) {
                return Err(Stop::NotMine);
            }
            out.push(first);
            table.add(old_code, first)?;
            old_code = code;
        } else {
            return Err(Stop::NotMine);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_known_streams() {
        let mut watch = Watch::default();
        assert_eq!(decode(b"", 1024, &mut watch).ok(), Some(Vec::new()));
        assert_eq!(decode(b"\x80@@", 1024, &mut watch).ok(), Some(Vec::new()));
        assert_eq!(
            decode(b"\x80\x10` ", 1024, &mut watch).ok(),
            Some(b"A".to_vec())
        );
        assert_eq!(
            decode(b"\x80\x10`P8\x08", 1024, &mut watch).ok(),
            Some(b"AAAAAA".to_vec())
        );
        assert_eq!(
            decode(
                b"\x80\x12\x0c\xa6\xc3a\xbcX +\x9b\xceF\xc3 \x86\x02",
                1024,
                &mut watch,
            )
            .ok(),
            Some(b"Hello, World!".to_vec())
        );
    }

    #[test]
    fn decodes_double_clear_and_no_initial_clear() {
        let mut watch = Watch::default();
        assert_eq!(
            decode(b"\x80\x10HD2$\x02\x00E#\x11\xc9\x10\x10", 1024, &mut watch,).ok(),
            Some(b"ABCDEFGH".to_vec())
        );
        assert_eq!(
            decode(b" \x90\x88dH\x08", 1024, &mut watch).ok(),
            Some(b"ABCD".to_vec())
        );
    }

    #[test]
    fn declines_invalid_code_and_limit() {
        let mut watch = Watch::default();
        assert!(matches!(
            decode(&[0x81, 0x00, 0x00], 1024, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"\x80\x10`P8\x08", 5, &mut watch),
            Err(Stop::NotMine)
        ));
        assert_eq!(
            decode(b"\x80\x10`P8\x08", 6, &mut watch).ok(),
            Some(b"AAAAAA".to_vec())
        );
    }
}
