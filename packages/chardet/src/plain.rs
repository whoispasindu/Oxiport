//! ASCII, UTF-8, and what is not text.

use crate::bytes::Counts;
use crate::found::Found;
use crate::tables::Id;

const ASCII: Id = Id::named("ascii");
const UTF_8: Id = Id::named("utf-8");

const MAX_ZEROS: f64 = 0.05;
const MAX_CONTROLS: f64 = 0.01;
const EBCDIC_TAB: u8 = 5;
const EBCDIC_LINE: u8 = 21;
const EBCDIC_SPACE: u8 = 64;
const EBCDIC_MIN_HIGH: f64 = 0.25;
const EBCDIC_MIN_SPACES: f64 = 0.02;
/// The original's compiled files for Linux on ARM multiply and add with a single rounding.
const ROUNDS_ONCE: bool = cfg!(all(target_os = "linux", target_arch = "aarch64"));

/// Finds ASCII text, also with a few zeros between its parts.
pub fn ascii(length: usize, counts: &Counts) -> Option<Found> {
    if length == 0 || counts.high() > 0 {
        return None;
    }
    let spaces = counts.count(b'\t') + counts.count(b'\n') + counts.count(b'\r');
    let others = length - spaces - counts.within(0x20..0x7F);
    let zeros = counts.count(0);
    if others == 0 {
        Some(Found::new(ASCII, 1.0))
    } else if others == zeros && zeros as f64 / length as f64 <= MAX_ZEROS {
        Some(Found::new(ASCII, 0.99))
    } else {
        None
    }
}

/// Tells whether the bytes are UTF-8, and gives an answer if they have more than ASCII.
pub fn utf8(data: &[u8]) -> (bool, Option<Found>) {
    let Err(error) = std::str::from_utf8(data) else {
        return (true, scored(data, data));
    };
    let mut end = error.valid_up_to();
    if error.error_len().is_some() {
        match unfinished(data) {
            Some(tail) if end >= tail => end = tail,
            _ => return (false, None),
        }
    }
    (true, scored(data, &data[..end]))
}

/// Returns where a character begins that goes past the end.
fn unfinished(data: &[u8]) -> Option<usize> {
    let start = data.len().saturating_sub(3);
    (start..data.len()).find(|&index| {
        let length = match data[index] {
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => 0,
        };
        index + length > data.len()
    })
}

fn scored(data: &[u8], valid: &[u8]) -> Option<Found> {
    let high = valid.iter().filter(|byte| !byte.is_ascii()).count();
    if high == 0 {
        return None;
    }
    let share = high as f64 / data.len() as f64;
    let (range, certainty) = (0.99 - 0.8, (share * 6.0).min(1.0));
    let confidence = if ROUNDS_ONCE {
        f64::mul_add(range, certainty, 0.8)
    } else {
        0.8 + range * certainty
    };
    Some(Found::new(UTF_8, confidence.min(0.99)))
}

/// Whether there are more control characters than in text. EBCDIC has some of them in text.
pub fn is_binary(length: usize, counts: &Counts) -> bool {
    let share = |count: usize| count as f64 / length as f64;
    let controls = counts.within(0..9) + counts.within(14..32);
    if length == 0 || share(controls) <= MAX_CONTROLS {
        return false;
    }
    let tabs = counts.count(EBCDIC_TAB);
    if share(controls - tabs - counts.count(EBCDIC_LINE)) > MAX_CONTROLS {
        return true;
    }
    let spaces = counts.count(EBCDIC_SPACE) + tabs;
    if spaces == length {
        return false;
    }
    let high = counts.high() as f64 / (length - spaces) as f64;
    high < EBCDIC_MIN_HIGH || share(spaces) < EBCDIC_MIN_SPACES
}
