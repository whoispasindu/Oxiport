//! Choosing what to try from the next byte of the text.

use std::collections::HashMap;

/// The bytes that a match can start with.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct FirstBytes {
    bits: [u64; 4],
    /// Whether a match may also need no byte at all.
    pub none: bool,
}

impl FirstBytes {
    /// Every byte, and the end of the text.
    pub const ANY: Self = Self {
        bits: [u64::MAX; 4],
        none: true,
    };

    /// The bytes of some ASCII characters, and maybe those that start any other character.
    pub fn of_set(ascii: u128, has_wide: bool) -> Self {
        let low = u64::try_from(ascii & u128::from(u64::MAX)).unwrap_or_default();
        let high = u64::try_from(ascii >> 64).unwrap_or_default();
        let wide = if has_wide { 0x001f_ffff_ffff_fffc } else { 0 };
        Self {
            bits: [low, high, 0, wide],
            none: false,
        }
    }

    fn iter(self) -> impl Iterator<Item = u8> {
        (0..=u8::MAX).filter(move |&byte| self.has(Some(byte)))
    }

    pub fn add(&mut self, byte: u8) {
        if let Some(bits) = self.bits.get_mut(usize::from(byte >> 6)) {
            *bits |= 1 << (byte & 63);
        }
    }

    pub fn has(&self, byte: Option<u8>) -> bool {
        match byte {
            Some(byte) => self
                .bits
                .get(usize::from(byte >> 6))
                .is_some_and(|bits| bits >> (byte & 63) & 1 == 1),
            None => self.none,
        }
    }

    pub fn or(self, other: Self) -> Self {
        self.combine(other, |a, b| a | b, self.none || other.none)
    }

    pub fn and(self, other: Self) -> Self {
        self.combine(other, |a, b| a & b, self.none && other.none)
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn combine(self, other: Self, join: fn(u64, u64) -> u64, none: bool) -> Self {
        let mut bits = self.bits;
        for (bits, other) in bits.iter_mut().zip(other.bits) {
            *bits = join(*bits, other);
        }
        Self { bits, none }
    }
}

/// Longer lists of choices get a table.
const MOST_WITHOUT_TABLE: usize = 4;

/// The choices that can match, in their order, depending on the next byte.
pub enum Dispatch {
    Few(Box<[(FirstBytes, u32)]>),
    Table(Box<Table>),
}

/// The choices for every next byte, and for the end of the text.
pub struct Table {
    lists: Vec<Box<[u32]>>,
    of_byte: [u16; 256],
    of_end: u16,
}

impl Dispatch {
    pub fn new(choices: Vec<(FirstBytes, u32)>) -> Self {
        if choices.len() > MOST_WITHOUT_TABLE {
            Self::Table(Box::new(Table::new(&choices)))
        } else {
            Self::Few(choices.into())
        }
    }

    /// The first possible choice from number `from` on, and where to look for the next one if there is another.
    pub fn pick(&self, byte: Option<u8>, from: usize) -> Option<(u32, Option<usize>)> {
        match self {
            Self::Few(choices) => {
                let is_possible = |(_, (first, _)): &(usize, &(FirstBytes, u32))| first.has(byte);
                let mut rest = choices.iter().enumerate().skip(from).filter(is_possible);
                let (_, (_, choice)) = rest.next()?;
                Some((*choice, rest.next().map(|(next, _)| next)))
            }
            Self::Table(table) => {
                let list = table.list(byte);
                let choice = *list.get(from)?;
                Some((choice, (from + 1 < list.len()).then_some(from + 1)))
            }
        }
    }
}

impl Table {
    fn new(choices: &[(FirstBytes, u32)]) -> Self {
        let mut of_bytes = vec![Vec::new(); 256];
        for (first, choice) in choices {
            for byte in first.iter() {
                if let Some(list) = of_bytes.get_mut(usize::from(byte)) {
                    list.push(*choice);
                }
            }
        }
        let at_end = choices.iter().filter(|(first, _)| first.none);
        let at_end: Vec<u32> = at_end.map(|(_, choice)| *choice).collect();
        let mut lists = Vec::new();
        let mut known = HashMap::new();
        let mut number = |list: Vec<u32>| {
            *known.entry(list).or_insert_with_key(|list| {
                lists.push(list.as_slice().into());
                u16::try_from(lists.len() - 1).unwrap_or_default()
            })
        };
        let of_end = number(at_end);
        let mut of_byte = [0; 256];
        for (place, list) in of_byte.iter_mut().zip(of_bytes) {
            *place = number(list);
        }
        Self {
            lists,
            of_byte,
            of_end,
        }
    }

    fn list(&self, byte: Option<u8>) -> &[u32] {
        let number = byte.and_then(|byte| self.of_byte.get(usize::from(byte)));
        let list = self.lists.get(usize::from(*number.unwrap_or(&self.of_end)));
        list.map_or(&[], |list| list)
    }
}
