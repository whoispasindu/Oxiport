//! How well bytes fit the pairs of a multi-byte encoding.

use crate::bytes::ByteSet;
use crate::tables::Id;

/// What a look at all multi-byte characters gave.
#[derive(Clone, Copy, Default)]
pub struct Structure {
    /// The share of first bytes that a fitting second byte follows.
    pub ratio: f64,
    /// How many bytes that are not ASCII belong to characters.
    pub bytes: usize,
    /// How many different first bytes there are.
    pub leads: usize,
}

const SHIFT_JIS_2004: Id = Id::named("shift_jis_2004");
const CP932: Id = Id::named("cp932");
const EUC_JIS_2004: Id = Id::named("euc_jis_2004");
const EUC_KR: Id = Id::named("euc_kr");
const CP949: Id = Id::named("cp949");
const GB18030: Id = Id::named("gb18030");
const BIG5HKSCS: Id = Id::named("big5hkscs");
const JOHAB: Id = Id::named("johab");

impl Structure {
    /// Looks at the bytes. Encodings that keep a state have no structure.
    pub fn of(data: &[u8], encoding: Id) -> Option<Self> {
        Some(match encoding {
            SHIFT_JIS_2004 => pairs(
                data,
                |lead| matches!(lead, 0x81..=0x9F | 0xE0..=0xEF),
                |trail| matches!(trail, 0x40..=0x7E | 0x80..=0xFC),
            ),
            CP932 => pairs(
                data,
                |lead| matches!(lead, 0x81..=0x9F | 0xE0..=0xFC),
                |trail| matches!(trail, 0x40..=0x7E | 0x80..=0xFC),
            ),
            CP949 => pairs(
                data,
                |lead| matches!(lead, 0x81..=0xC8 | 0xCA..=0xFD),
                |trail| matches!(trail, b'A'..=b'Z' | b'a'..=b'z' | 0x81..=0xFE),
            ),
            BIG5HKSCS => pairs(
                data,
                |lead| matches!(lead, 0x87..=0xFE),
                |trail| matches!(trail, 0x40..=0x7E | 0xA1..=0xFE),
            ),
            JOHAB => pairs(
                data,
                |lead| matches!(lead, 0x84..=0xD3 | 0xD8..=0xDE | 0xE0..=0xF9),
                |trail| matches!(trail, 0x31..=0x7E | 0x91..=0xFE),
            ),
            EUC_KR => pairs(data, is_euc, is_euc),
            EUC_JIS_2004 => scan(
                data,
                |lead| matches!(lead, 0x8E | 0x8F) || is_euc(lead),
                euc_jp,
            ),
            GB18030 => scan(data, |lead| matches!(lead, 0x81..=0xFE), gb18030),
            _ => return None,
        })
    }
}

fn is_euc(byte: u8) -> bool {
    matches!(byte, 0xA1..=0xFE)
}

fn euc_jp(rest: &[u8]) -> Option<(usize, usize)> {
    match *rest {
        [0x8E, 0xA1..=0xDF, ..] => Some((2, 2)),
        [0x8E, ..] => None,
        [0x8F, second, third, ..] if is_euc(second) && is_euc(third) => Some((3, 3)),
        [0x8F, ..] => None,
        [_, second, ..] if is_euc(second) => Some((2, 2)),
        _ => None,
    }
}

fn gb18030(rest: &[u8]) -> Option<(usize, usize)> {
    match *rest {
        [_, b'0'..=b'9', 0x81..=0xFE, b'0'..=b'9', ..] => Some((4, 2)),
        [0xA1..=0xF7, second, ..] if is_euc(second) => Some((2, 2)),
        _ => None,
    }
}

fn pairs(data: &[u8], is_lead: impl Fn(u8) -> bool, is_trail: impl Fn(u8) -> bool) -> Structure {
    scan(data, is_lead, |rest| {
        let trail = *rest.get(1)?;
        is_trail(trail).then(|| (2, 1 + usize::from(!trail.is_ascii())))
    })
}

/// Goes over the bytes. `read` gives the length of the character at the start of the bytes it gets, and how many of its
/// bytes count.
fn scan(
    data: &[u8],
    is_lead: impl Fn(u8) -> bool,
    read: impl Fn(&[u8]) -> Option<(usize, usize)>,
) -> Structure {
    let (mut leads, mut valid, mut bytes) = (0usize, 0usize, 0);
    let mut seen = ByteSet::default();
    let mut position = 0;
    while let Some(&byte) = data.get(position) {
        position += 1;
        if byte.is_ascii() || !is_lead(byte) {
            continue;
        }
        leads += 1;
        if let Some((length, counted)) = read(&data[position - 1..]) {
            valid += 1;
            bytes += counted;
            seen.add(byte);
            position += length - 1;
        }
    }
    Structure {
        ratio: if leads > 0 {
            valid as f64 / leads as f64
        } else {
            0.0
        },
        bytes,
        leads: seen.len(),
    }
}
