//! What `unicodedata` says about code points, the same in all the Python versions of the table.

use crate::unicode_tables::RUNS;

const MARK: u16 = 0x10;
const NAMED: u16 = 0x20;
const UNSTABLE: u16 = 0x40;
const CHECK_NFC: u16 = 0x80;

/// The bidirectional class of a code point, as far as the rules tell classes apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bidi {
    None,
    L,
    R,
    Al,
    An,
    En,
    Es,
    Cs,
    Et,
    On,
    Bn,
    Nsm,
    Other,
}

const CLASSES: [Bidi; 13] = [
    Bidi::None,
    Bidi::L,
    Bidi::R,
    Bidi::Al,
    Bidi::An,
    Bidi::En,
    Bidi::Es,
    Bidi::Cs,
    Bidi::Et,
    Bidi::On,
    Bidi::Bn,
    Bidi::Nsm,
    Bidi::Other,
];

/// The properties of one code point.
#[derive(Debug, Clone, Copy)]
pub struct Props(u16);

impl Props {
    /// Looks up a character. With `is_known` false only ASCII is trusted.
    pub fn of(character: char, is_known: bool) -> Self {
        if !is_known && !character.is_ascii() {
            return Self(UNSTABLE);
        }
        let code = u32::from(character);
        let after = RUNS.partition_point(|&(start, _)| start <= code);
        let run = after.checked_sub(1).and_then(|at| RUNS.get(at));
        Self(run.map_or(UNSTABLE, |&(_, packed)| packed))
    }

    /// Whether Python versions may disagree about this code point.
    pub fn is_unstable(self) -> bool {
        self.0 & UNSTABLE != 0
    }

    pub fn bidi(self) -> Bidi {
        CLASSES
            .get(usize::from(self.0 & 0xf))
            .copied()
            .unwrap_or(Bidi::Other)
    }

    /// Whether the general category starts with `M`.
    pub fn is_mark(self) -> bool {
        self.0 & MARK != 0
    }

    /// Whether `unicodedata.name` knows it.
    pub fn is_named(self) -> bool {
        self.0 & NAMED != 0
    }

    pub fn combining(self) -> u16 {
        self.0 >> 8
    }

    /// Whether text with it may not be in NFC although the order of its marks is right.
    pub fn needs_nfc_check(self) -> bool {
        self.0 & (CHECK_NFC | UNSTABLE) != 0
    }
}
