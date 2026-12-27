//! Sets and counts of bytes.

/// A set of bytes.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct ByteSet(pub [u64; 4]);

impl ByteSet {
    pub const fn of(bytes: &[u8]) -> Self {
        let mut set = Self([0; 4]);
        let mut index = 0;
        while index < bytes.len() {
            set.0[bytes[index] as usize >> 6] |= 1 << (bytes[index] & 63);
            index += 1;
        }
        set
    }

    pub fn add(&mut self, byte: u8) {
        self.0[byte as usize >> 6] |= 1 << (byte & 63);
    }

    pub fn has(&self, byte: u8) -> bool {
        self.0[byte as usize >> 6] >> (byte & 63) & 1 == 1
    }

    pub fn len(&self) -> usize {
        self.0.iter().map(|part| part.count_ones() as usize).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.0 == [0; 4]
    }

    pub fn and(&self, other: &Self) -> Self {
        Self(std::array::from_fn(|index| self.0[index] & other.0[index]))
    }
}

/// How often every byte occurs.
pub struct Counts([usize; 256]);

impl Counts {
    pub fn of(data: &[u8]) -> Self {
        let mut lanes = [[0usize; 256]; 4];
        let (chunks, rest) = data.as_chunks::<4>();
        for chunk in chunks {
            lanes[0][chunk[0] as usize] += 1;
            lanes[1][chunk[1] as usize] += 1;
            lanes[2][chunk[2] as usize] += 1;
            lanes[3][chunk[3] as usize] += 1;
        }
        for &byte in rest {
            lanes[0][byte as usize] += 1;
        }
        Self(std::array::from_fn(|byte| {
            lanes.iter().map(|lane| lane[byte]).sum()
        }))
    }

    pub fn has(&self, byte: u8) -> bool {
        self.0[byte as usize] > 0
    }

    pub fn count(&self, byte: u8) -> usize {
        self.0[byte as usize]
    }

    /// Counts the bytes in a range.
    pub fn within(&self, range: std::ops::Range<usize>) -> usize {
        self.0[range].iter().sum()
    }

    /// Counts the bytes that are not ASCII.
    pub fn high(&self) -> usize {
        self.within(128..256)
    }

    pub fn set(&self) -> ByteSet {
        let mut set = ByteSet::default();
        for (byte, &count) in self.0.iter().enumerate() {
            set.0[byte >> 6] |= ((count > 0) as u64) << (byte & 63);
        }
        set
    }
}

/// Finds bytes from a position on.
pub fn find(data: &[u8], wanted: &[u8], start: usize) -> Option<usize> {
    let rest = data.get(start..)?;
    let found = rest
        .windows(wanted.len())
        .position(|window| window == wanted);
    Some(start + found?)
}

/// Whether the bytes at a position are these, in any case.
pub fn is_at(data: &[u8], position: usize, wanted: &[u8]) -> bool {
    data.get(position..position + wanted.len())
        .is_some_and(|part| part.eq_ignore_ascii_case(wanted))
}

/// Whether a byte is a character of ASCII text.
pub fn is_plain(byte: &u8) -> bool {
    matches!(byte, b'\t' | b'\n' | b'\r' | b' '..=b'~')
}
