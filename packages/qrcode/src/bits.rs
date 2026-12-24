//! From text to the bytes in the symbol.

use crate::blocks;
use crate::galois;

const ALPHANUMERIC: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

/// How a piece of data is written.
#[derive(Clone, Copy)]
pub enum Mode {
    Number,
    Alphanumeric,
    Byte,
}

impl Mode {
    /// The mode with this number in the library.
    pub fn new(number: u8) -> Option<Self> {
        match number {
            1 => Some(Self::Number),
            2 => Some(Self::Alphanumeric),
            4 => Some(Self::Byte),
            _ => None,
        }
    }

    fn number(self) -> u32 {
        match self {
            Self::Number => 1,
            Self::Alphanumeric => 2,
            Self::Byte => 4,
        }
    }

    fn length_bits(self, version: usize) -> usize {
        let (small, medium, large) = match self {
            Self::Number => (10, 12, 14),
            Self::Alphanumeric => (9, 11, 13),
            Self::Byte => (8, 16, 16),
        };
        match size_class(version) {
            0 => small,
            1 => medium,
            _ => large,
        }
    }
}

/// Which of the three sets of length fields a version uses.
pub fn size_class(version: usize) -> usize {
    usize::from(version >= 10) + usize::from(version >= 27)
}

/// One piece of data.
pub struct Piece<'a> {
    pub mode: Mode,
    pub data: &'a [u8],
}

impl Piece<'_> {
    /// Whether every byte can be written in the mode of the piece.
    pub fn is_valid(&self) -> bool {
        match self.mode {
            Mode::Number => self.data.iter().all(u8::is_ascii_digit),
            Mode::Alphanumeric => self.data.iter().all(|byte| ALPHANUMERIC.contains(byte)),
            Mode::Byte => true,
        }
    }

    fn data_bits(&self) -> usize {
        let count = self.data.len();
        match self.mode {
            Mode::Number => count / 3 * 10 + [0, 4, 7].get(count % 3).copied().unwrap_or(0),
            Mode::Alphanumeric => count / 2 * 11 + count % 2 * 6,
            Mode::Byte => count * 8,
        }
    }

    fn write(&self, bits: &mut Bits) {
        match self.mode {
            Mode::Number => self.data.chunks(3).for_each(|chunk| {
                let value = chunk
                    .iter()
                    .fold(0, |sum, byte| sum * 10 + u32::from(byte.wrapping_sub(b'0')));
                bits.put(value, chunk.len() * 3 + 1);
            }),
            Mode::Alphanumeric => self.data.chunks(2).for_each(|chunk| {
                let value = chunk
                    .iter()
                    .fold(0, |sum, byte| sum * 45 + alphanumeric(*byte));
                bits.put(value, chunk.len() * 5 + 1);
            }),
            Mode::Byte => self
                .data
                .iter()
                .for_each(|byte| bits.put(u32::from(*byte), 8)),
        }
    }
}

fn alphanumeric(byte: u8) -> u32 {
    ALPHANUMERIC
        .iter()
        .position(|item| *item == byte)
        .map_or(0, |index| index as u32)
}

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    length: usize,
}

impl Bits {
    fn put(&mut self, value: u32, count: usize) {
        for i in (0..count).rev() {
            if self.length.is_multiple_of(8) {
                self.bytes.push(0);
            }
            if value >> i & 1 == 1
                && let Some(last) = self.bytes.last_mut()
            {
                *last |= 0x80 >> (self.length % 8);
            }
            self.length += 1;
        }
    }
}

/// How many bits the pieces need in a version.
pub fn needed(pieces: &[Piece], version: usize) -> usize {
    pieces
        .iter()
        .map(|piece| 4 + piece.mode.length_bits(version) + piece.data_bits())
        .sum()
}

/// All bytes of the symbol in the order they are drawn, or `None` if the data does not fit.
pub fn encode(pieces: &[Piece], version: usize, level: usize) -> Option<Vec<u8>> {
    let limit = blocks::capacity(version, level)?;
    if needed(pieces, version) > limit {
        return None;
    }
    let mut bits = Bits::default();
    for piece in pieces {
        bits.put(piece.mode.number(), 4);
        bits.put(piece.data.len() as u32, piece.mode.length_bits(version));
        piece.write(&mut bits);
    }
    bits.put(0, (limit - bits.length).min(4));
    let padding = [0xec, 0x11]
        .iter()
        .copied()
        .cycle()
        .take(limit / 8 - bits.bytes.len());
    bits.bytes.extend(padding);
    interleave(&bits.bytes, version, level)
}

fn interleave(bytes: &[u8], version: usize, level: usize) -> Option<Vec<u8>> {
    let groups = blocks::groups(version, level)?;
    let generator = galois::generator(groups.first().map(|(_, all, data)| all - data)?);
    let mut rest = bytes;
    let mut data = Vec::new();
    for &(count, _, size) in groups {
        for _ in 0..count {
            let (block, after) = rest.split_at_checked(size)?;
            data.push(block);
            rest = after;
        }
    }
    let checks: Vec<Vec<u8>> = data
        .iter()
        .map(|block| galois::remainder(block, &generator))
        .collect();
    let mut result = woven(&data);
    result.extend(woven(&checks));
    Some(result)
}

fn woven<T: AsRef<[u8]>>(blocks: &[T]) -> Vec<u8> {
    let longest = blocks
        .iter()
        .map(|block| block.as_ref().len())
        .max()
        .unwrap_or(0);
    (0..longest)
        .flat_map(|i| {
            blocks
                .iter()
                .filter_map(move |block| block.as_ref().get(i).copied())
        })
        .collect()
}
