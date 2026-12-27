//! The models of the original and what Python's codecs do, as tables.

#[rustfmt::skip]
mod names;

pub use names::{ART, LANGUAGES, MODEL_LANGUAGES, RARE, ROOTS};

/// How many models there are.
pub const MODELS: usize = MODEL_LANGUAGES.len();

/// The least power of two that has room for all models.
pub const ROOM: usize = MODELS.next_power_of_two();

/// How many bytes one character of a single-byte encoding takes in the table.
const CHARACTER: usize = 3;

/// The size of a table with one entry for every byte.
const BYTES: usize = 256;

static WEIGHTS: &[u8] = include_bytes!("tables/weights.bin");
static MAXIMA: &[u8] = include_bytes!("tables/maxima.bin");
static NORMS: &[u8] = include_bytes!("tables/norms.bin");
static PAIRS: &[u8] = include_bytes!("tables/pairs.bin");
static SCRIPTS: &[u8] = include_bytes!("tables/scripts.bin");
static LONE: &[u8] = include_bytes!("tables/lone.bin");
static CHARACTERS: &[u8] = include_bytes!("tables/characters.bin");
static COMMONNESS: &[u8] = include_bytes!("../python/oxiport_chardet/models/idf.bin");

/// An encoding of the registry.
pub struct Encoding {
    pub name: &'static str,
    pub era: i64,
    pub cjk: bool,
    pub language: Option<u8>,
    pub models: (usize, usize),
    pub undefined: [u64; 4],
}

/// The place of an encoding in the registry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Id(u8);

impl Id {
    /// Returns all encodings in the order of the registry.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..names::ENCODINGS.len() as u8).map(Self)
    }

    /// Returns the encoding with this exact name.
    pub const fn named(name: &str) -> Self {
        let mut index = 0;
        while index < names::ENCODINGS.len() {
            if is_same(names::ENCODINGS[index].name, name) {
                return Self(index as u8);
            }
            index += 1;
        }
        panic!("not in the registry")
    }

    /// Returns the encoding with this name or alias, given in lower case.
    pub fn labelled(label: &str) -> Option<Self> {
        let found = names::LABELS.binary_search_by_key(&label, |entry| entry.0);
        Some(Self(names::LABELS[found.ok()?].1))
    }

    pub fn info(self) -> &'static Encoding {
        &names::ENCODINGS[self.0 as usize]
    }

    /// Returns the numbers of the encoding's models.
    pub fn models(self) -> std::ops::Range<usize> {
        let (first, count) = self.info().models;
        first..first + count
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// Returns the character of a single byte, if the byte has a meaning alone, and its category.
    pub fn character(self, byte: u8) -> (Option<u16>, u8) {
        let at = (self.index() * BYTES + byte as usize) * CHARACTER;
        let found = u16::from_le_bytes([CHARACTERS[at], CHARACTERS[at + 1]]);
        ((found != u16::MAX).then_some(found), CHARACTERS[at + 2])
    }
}

const fn is_same(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}

/// A set of encodings.
#[derive(Clone, Copy, Default)]
pub struct Encodings(u128);

impl Encodings {
    pub fn has(self, id: Id) -> bool {
        self.0 >> id.0 & 1 == 1
    }

    pub fn add(&mut self, id: Id) {
        self.0 |= 1 << id.0;
    }

    pub fn remove(&mut self, id: Id) {
        self.0 &= !(1 << id.0);
    }

    pub fn and(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Returns the encodings of some eras.
    pub fn of_era(eras: i64) -> Self {
        let mut found = Self::default();
        Id::all()
            .filter(|id| id.info().era & eras != 0)
            .for_each(|id| found.add(id));
        found
    }

    pub fn iter(self) -> impl Iterator<Item = Id> {
        Id::all().filter(move |id| self.has(*id))
    }
}

/// Two encodings that are easily confused.
pub struct Pair {
    pub first: Id,
    pub second: Id,
    /// The bytes that differ, each with the categories of its two characters.
    pub differences: &'static [u8],
}

impl Pair {
    /// Returns the pair of two encodings, whichever of them comes first in it.
    pub fn of(one: Id, other: Id) -> Option<Self> {
        let place = |a: Id, b: Id| {
            names::PAIRS
                .iter()
                .find(|pair| (pair.0, pair.1) == (a.0, b.0))
        };
        let pair = place(one, other).or_else(|| place(other, one))?;
        let start = pair.2 as usize * 3;
        Some(Self {
            first: Id(pair.0),
            second: Id(pair.1),
            differences: &PAIRS[start..start + pair.3 as usize * 3],
        })
    }
}

/// Returns the models that have a pair of bytes: a number of two bytes and a weight each.
pub fn weights(pair: u16) -> &'static [[u8; 3]] {
    const STARTS: usize = 65537 * 4;
    let start = |index: usize| {
        let bytes = &WEIGHTS[index * 4..index * 4 + 4];
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
    };
    let index = pair as usize;
    WEIGHTS[STARTS + start(index)..STARTS + start(index + 1)]
        .as_chunks()
        .0
}

/// Returns the largest weight of every model for pairs that begin with this byte.
pub fn maxima(first: usize) -> &'static [u8] {
    &MAXIMA[first * MODELS..(first + 1) * MODELS]
}

/// Returns the length of a model as a vector, plain or weighted for languages.
pub fn norm(model: usize, is_language: bool) -> f64 {
    let at = (model * 2 + is_language as usize) * 8;
    let mut bytes = [0; 8];
    bytes.copy_from_slice(&NORMS[at..at + 8]);
    f64::from_le_bytes(bytes)
}

/// Returns the sets of scripts that a UTF-16 unit is written together with, as bits. It has none if it is no character.
pub fn script_sets(unit: u16) -> u128 {
    let runs = SCRIPTS.as_chunks::<3>().0;
    let next = runs.partition_point(|run| u16::from_le_bytes([run[0], run[1]]) <= unit);
    names::SCRIPT_SETS[runs[next - 1][2] as usize]
}

/// Whether text is likely to have this character between characters of ASCII.
pub fn is_lone_character(unit: u16) -> bool {
    LONE[unit as usize >> 3] >> (unit & 7) & 1 == 1
}

/// Returns how much a pair of bytes tells: 1 if every model has it.
pub fn rarity(pair: u16) -> u8 {
    COMMONNESS[pair as usize]
}
