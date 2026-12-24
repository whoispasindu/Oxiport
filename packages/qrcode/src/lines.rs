//! Symbols as bits, to look at many cells at once.

use std::ops::{BitAnd, BitOr, BitXor, Not};

/// A row or column of cells, with the first one in the lowest bit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Line<const N: usize>([u64; N]);

impl<const N: usize> Line<N> {
    /// A line without dark cells.
    pub const EMPTY: Self = Self([0; N]);

    /// A line with this many dark cells at the start.
    pub fn first(count: usize) -> Self {
        Self(std::array::from_fn(|i| {
            match count.saturating_sub(i * 64) {
                0 => 0,
                left @ 1..64 => (1 << left) - 1,
                _ => u64::MAX,
            }
        }))
    }

    /// Twelve cells, again and again.
    pub fn repeated(cells: [bool; 12]) -> Self {
        let pattern = cells
            .iter()
            .rev()
            .fold(0u64, |bits, cell| bits << 1 | u64::from(*cell));
        Self(std::array::from_fn(|i| {
            let turn = i * 4 % 12;
            let turned = (pattern >> turn | pattern << (12 - turn)) & 0xfff;
            turned.wrapping_mul(0x1001_0010_0100_1001)
        }))
    }

    /// Make a cell dark or light.
    pub fn set(&mut self, index: usize, is_dark: bool) {
        if let Some(word) = self.0.get_mut(index / 64) {
            *word = *word & !(1 << (index % 64)) | u64::from(is_dark) << (index % 64);
        }
    }

    /// The line without its first cells. The count is from 1 to 63.
    pub fn skip(self, count: u32) -> Self {
        Self(std::array::from_fn(|i| {
            let here = self.0.get(i).map_or(0, |word| word >> count);
            here | self.0.get(i + 1).map_or(0, |word| word << (64 - count))
        }))
    }

    /// How many cells are dark.
    pub fn count(self) -> usize {
        self.0.iter().map(|word| word.count_ones() as usize).sum()
    }
}

macro_rules! operator {
    ($name:ident, $method:ident) => {
        impl<const N: usize> $name for Line<N> {
            type Output = Self;

            fn $method(mut self, other: Self) -> Self {
                self.0
                    .iter_mut()
                    .zip(other.0)
                    .for_each(|(word, other)| *word = word.$method(other));
                self
            }
        }
    };
}

operator!(BitAnd, bitand);
operator!(BitOr, bitor);
operator!(BitXor, bitxor);

impl<const N: usize> Not for Line<N> {
    type Output = Self;

    fn not(self) -> Self {
        Self(self.0.map(|word| !word))
    }
}

#[cfg(test)]
mod tests {
    use super::Line;

    #[test]
    fn patterns_repeat_across_words() {
        let cells = std::array::from_fn(|i| i % 12 == 1 || i % 12 == 7);
        let mut expected = Line::<3>::EMPTY;
        (0..192)
            .filter(|i| i % 12 == 1 || i % 12 == 7)
            .for_each(|i| expected.set(i, true));
        assert_eq!(Line::repeated(cells), expected);
    }

    #[test]
    fn skipping_moves_bits_between_words() {
        let mut line = Line::<2>::EMPTY;
        line.set(70, true);
        let mut expected = Line::<2>::EMPTY;
        expected.set(60, true);
        assert_eq!(line.skip(10), expected);
        assert_eq!(Line::<2>::first(70).count(), 70);
        assert_eq!(Line::<2>::first(64).count(), 64);
    }
}
