//! How often every pair of bytes occurs.

use std::cell::Cell;

use crate::bytes::ByteSet;
use crate::tables::{ROOTS, rarity};

/// One counter for every pair of bytes.
type Counters = Box<[u32]>;

/// How much larger than one the weights of languages are, so that they are whole numbers.
const SCALE: f64 = 16.0;

/// Bytes that say nothing when they are repeated.
const SPACES: ByteSet = ByteSet::of(b" \t\n\x0b\x0c\r\xa0");

thread_local! {
    static COUNTERS: Cell<Option<Counters>> = const { Cell::new(None) };
}

/// The pairs of bytes in a text with their weights.
#[derive(Default)]
pub struct Profile {
    pub pairs: Vec<(u16, u64)>,
    pub norm: f64,
}

impl Profile {
    /// Weighs all pairs of bytes to find the encoding.
    pub fn of(data: &[u8]) -> Self {
        Self::with_norm(count(data, is_telling), 1.0)
    }

    /// Weighs all pairs of bytes to find the language.
    pub fn of_language(data: &[u8]) -> Self {
        let mut profile = Self::with_norm(count(data, is_telling), SCALE);
        for (pair, weight) in &mut profile.pairs {
            *weight *= u64::from(ROOTS[rarity(*pair) as usize]);
        }
        profile
    }

    /// Weighs the pairs of bytes that have one of these bytes.
    pub fn around(data: &[u8], bytes: &ByteSet) -> Self {
        let pairs = count(data, |first, second| bytes.has(first) || bytes.has(second));
        Self::with_norm(pairs, 1.0)
    }

    fn with_norm(pairs: Vec<(u16, u64)>, scale: f64) -> Self {
        let squares: u64 = pairs.iter().map(|(_, weight)| weight * weight).sum();
        let norm = scale * (squares as f64).sqrt();
        Self { pairs, norm }
    }
}

fn is_telling(first: u8, second: u8) -> bool {
    first != second || !SPACES.has(first)
}

fn count(data: &[u8], is_wanted: impl Fn(u8, u8) -> bool) -> Vec<(u16, u64)> {
    let fresh = || vec![0; 1 << 16].into_boxed_slice();
    let mut counters = COUNTERS.take().unwrap_or_else(fresh);
    let mut pairs = Vec::new();
    for window in data.windows(2) {
        let (first, second) = (window[0], window[1]);
        if is_wanted(first, second) {
            let pair = u16::from_be_bytes([first, second]);
            let counter = &mut counters[pair as usize];
            if *counter == 0 {
                pairs.push(pair);
            }
            *counter += 1;
        }
    }
    let weigh = |pair: u16| {
        let times = std::mem::take(&mut counters[pair as usize]);
        (pair, u64::from(times) * u64::from(rarity(pair)))
    };
    let weighed = pairs.into_iter().map(weigh).collect();
    COUNTERS.set(Some(counters));
    weighed
}
