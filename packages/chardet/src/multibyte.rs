//! Which bytes the multi-byte codecs of Python can decode.

use crate::tables::Id;

static TABLES: &[u8] = include_bytes!("tables/multibyte.bin");

/// The sizes of the tables of one codec: a bit for every byte, twice, and for every pair of bytes.
const SET: usize = 32;
const PAIRS: usize = 4096;
const CODEC: usize = SET * 2 + PAIRS;

/// The order of the codecs in the tables.
const CODECS: [Id; 8] = [
    Id::named("big5hkscs"),
    Id::named("cp932"),
    Id::named("cp949"),
    Id::named("euc_jis_2004"),
    Id::named("euc_kr"),
    Id::named("gb18030"),
    Id::named("johab"),
    Id::named("shift_jis_2004"),
];
const EUC_JIS_2004: usize = 3;
const EUC_KR: usize = 4;
const GB18030: usize = 5;
const COUNT: usize = 9;

/// The byte that begins three bytes in EUC-JP, and the one that begins a composed syllable in EUC-KR.
const THREE: u8 = 0x8F;
const COMPOSED: u8 = 0xA4;
const FILLER: u8 = 0xD4;

/// A multi-byte codec.
#[derive(Clone, Copy)]
pub struct Codec(usize);

/// How decoding ended.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum End {
    Complete,
    Unfinished,
    Wrong,
}

enum Step {
    Whole(usize),
    Unfinished,
    Wrong,
}

impl Codec {
    /// The plain Shift JIS codec, which is not in the registry.
    pub const SHIFT_JIS: Self = Self(8);

    pub fn of(encoding: Id) -> Option<Self> {
        CODECS.iter().position(|id| *id == encoding).map(Self)
    }

    fn has(self, table: usize, bit: usize) -> bool {
        has(self.0 * CODEC + table, bit)
    }

    /// Reads one character that begins with a byte that is not ASCII.
    fn step(self, rest: &[u8]) -> Step {
        let first = rest[0];
        if self.has(0, first as usize) {
            return Step::Whole(1);
        }
        if !self.has(SET, first as usize) {
            return Step::Wrong;
        }
        let Some(&second) = rest.get(1) else {
            return Step::Unfinished;
        };
        match self.0 {
            GB18030 if second.is_ascii_digit() => return four(rest),
            EUC_KR if (first, second) == (COMPOSED, FILLER) => return composed(rest),
            EUC_JIS_2004 if first == THREE => return three(rest),
            _ => {}
        }
        if self.has(SET * 2, pair(first, second)) {
            Step::Whole(2)
        } else {
            Step::Wrong
        }
    }

    /// Tells how decoding all the bytes ends.
    pub fn check(self, data: &[u8]) -> End {
        let mut position = 0;
        while let Some(&byte) = data.get(position) {
            if byte.is_ascii() {
                position += 1;
                continue;
            }
            match self.step(&data[position..]) {
                Step::Whole(length) => position += length,
                Step::Unfinished => return End::Unfinished,
                Step::Wrong => return End::Wrong,
            }
        }
        End::Complete
    }
}

fn has(table: usize, bit: usize) -> bool {
    TABLES[table + bit / 8] >> (bit % 8) & 1 == 1
}

fn pair(first: u8, second: u8) -> usize {
    (first as usize & 127) << 8 | second as usize
}

fn three(rest: &[u8]) -> Step {
    match rest.get(2) {
        None => Step::Unfinished,
        Some(&third) if rest[1] >= 128 && has(COUNT * CODEC, pair(rest[1], third)) => {
            Step::Whole(3)
        }
        Some(_) => Step::Wrong,
    }
}

fn four(rest: &[u8]) -> Step {
    let Some(&[first, second, third, fourth]) = rest.first_chunk() else {
        return Step::Unfinished;
    };
    if !matches!(first, 0x81..=0xFE) || !matches!(third, 0x81..=0xFE) || !fourth.is_ascii_digit() {
        return Step::Wrong;
    }
    let digits = |lead: u8, digit: u8, base: u8| (lead - base) as u32 * 10 + (digit - b'0') as u32;
    let low = digits(third, fourth, 0x81);
    let is_valid = match first {
        0x81..=0x84 => digits(first, second, 0x81) * 1260 + low < 39420,
        0x90.. => digits(first, second, 0x90) * 1260 + low < 0x10_0000,
        _ => false,
    };
    if is_valid {
        Step::Whole(4)
    } else {
        Step::Wrong
    }
}

fn composed(rest: &[u8]) -> Step {
    const PLACES: usize = (COUNT * CODEC) + PAIRS;
    let Some(syllable) = rest.first_chunk::<8>() else {
        return Step::Unfinished;
    };
    let is_valid = (0..3).all(|place| {
        let at = place * 2 + 2;
        syllable[at] == COMPOSED && has(PLACES + place * SET, syllable[at + 1] as usize)
    });
    if is_valid {
        Step::Whole(8)
    } else {
        Step::Wrong
    }
}
