//! Repairs to bytes that are almost UTF-8.

const SPACE: u8 = b' ';
const NO_BREAK_SPACE: u8 = 0xa0;
const SUBSTITUTE: u8 = 0x1a;
const REPLACEMENT: &[u8] = "\u{fffd}".as_bytes();
/// What makes `à` part of a Portuguese word instead of a word of its own.
const A_GRAVE_ENDINGS: [&[u8]; 5] = [b" ", b"quele", b"quela", b"quilo", b"s "];

/// Replaces what `find` recognises at each position. It returns how many bytes to replace, and with what.
fn replace(bytes: &[u8], find: impl Fn(&[u8]) -> Option<(usize, Vec<u8>)>) -> Vec<u8> {
    let mut replaced = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some((first, others)) = rest.split_first() {
        if let Some((length, replacement)) = find(rest) {
            replaced.extend(replacement);
            rest = rest.get(length..).unwrap_or_default();
        } else {
            replaced.push(*first);
            rest = others;
        }
    }
    replaced
}

fn is_continuation(byte: u8) -> bool {
    matches!(byte, 0x80..=0xbf)
}

/// A continuation byte that is neither an ellipsis nor a no-break space in Windows-1252.
fn is_likely_continuation(byte: u8) -> bool {
    is_continuation(byte) && byte != 0x85 && byte != NO_BREAK_SPACE
}

/// Returns the length of a UTF-8 sequence in which a space stands for byte A0.
fn altered_length(bytes: &[u8]) -> Option<usize> {
    match *bytes {
        [0xc2 | 0xc3 | 0xc5 | 0xce | 0xd0 | 0xd9, SPACE, ..] => Some(2),
        [0xe2 | 0xe3, SPACE, third, ..] if is_likely_continuation(third) => Some(3),
        [0xe0..=0xe3, second, SPACE, ..] if is_likely_continuation(second) => Some(3),
        [0xf0, second, third, fourth, ..] => {
            let others = [second, third, fourth];
            let spaces = others.iter().filter(|byte| **byte == SPACE).count();
            let continuations = others.iter().filter(|byte| is_continuation(**byte)).count();
            (spaces == 1 && continuations == 2).then_some(4)
        }
        _ => None,
    }
}

/// Whether some UTF-8 sequence has a space instead of byte A0.
pub fn is_altered(bytes: &[u8]) -> bool {
    (0..bytes.len()).any(|start| altered_length(&bytes[start..]).is_some())
}

/// Puts byte A0 back where a space replaced it.
pub fn restore_byte_a0(bytes: &[u8]) -> Vec<u8> {
    let words = replace(bytes, |rest| match rest {
        [0xc3, SPACE, after @ ..]
            if !A_GRAVE_ENDINGS
                .iter()
                .any(|ending| after.starts_with(ending)) =>
        {
            Some((2, vec![0xc3, NO_BREAK_SPACE, SPACE]))
        }
        _ => None,
    });
    replace(&words, |rest| {
        let sequence = rest.get(..altered_length(rest)?)?;
        let restored = sequence.iter().map(|byte| {
            if *byte == SPACE {
                NO_BREAK_SPACE
            } else {
                *byte
            }
        });
        Some((sequence.len(), restored.collect()))
    })
}

/// Returns the length of a UTF-8 or CESU-8 sequence in which some bytes are lost.
fn lossy_length(bytes: &[u8]) -> Option<usize> {
    let lost = |byte: u8| byte == SUBSTITUTE || byte == b'?';
    let kept = |byte: u8| byte == SUBSTITUTE || is_continuation(byte);
    let one_is_lost = |others: &[u8]| {
        (0..others.len()).any(|index| {
            let mut numbered = others.iter().enumerate();
            numbered.all(|(other, byte)| {
                if other == index {
                    lost(*byte)
                } else {
                    kept(*byte)
                }
            })
        })
    };
    match bytes {
        [0xc2..=0xdf, SUBSTITUTE, ..] | [0xc2 | 0xc3, b'?', ..] => Some(2),
        [0xed, 0xa0..=0xaf, third, 0xed, 0xb0..=0xbf, last, ..]
            if lost(*third) && (lost(*last) || is_continuation(*last))
                || lost(*last) && (lost(*third) || is_continuation(*third)) =>
        {
            Some(6)
        }
        [0xe0..=0xef, second, third, ..] if one_is_lost(&[*second, *third]) => Some(3),
        [0xf0..=0xf4, second, third, fourth, ..] if one_is_lost(&[*second, *third, *fourth]) => {
            Some(4)
        }
        [SUBSTITUTE, ..] => Some(1),
        _ => None,
    }
}

/// Replaces sequences in which bytes are lost with the replacement character.
pub fn replace_lossy_sequences(bytes: &[u8]) -> Vec<u8> {
    replace(bytes, |rest| {
        lossy_length(rest).map(|length| (length, REPLACEMENT.to_vec()))
    })
}
