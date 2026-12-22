//! The `utf-8-variants` decoder: UTF-8, CESU-8 and Java's null character.

const NULL: u8 = 0xc0;
const SURROGATE: u8 = 0xed;

/// Decodes bytes, or returns nothing if they have an error.
pub fn decode(bytes: &[u8]) -> Option<String> {
    let mut text = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some(start) = (0..rest.len()).find(|start| is_special(&rest[*start..])) {
        let (ordinary, special) = rest.split_at(start);
        text.push_str(str::from_utf8(ordinary).ok()?);
        let (character, length) = decode_special(special)?;
        text.push(character);
        rest = &special[length..];
    }
    text.push_str(str::from_utf8(rest).ok()?);
    Some(text)
}

/// Whether only a line break or nothing is left. The original's patterns take both for the end of the input.
fn is_end(rest: &[u8]) -> bool {
    matches!(rest, [] | [b'\n'])
}

/// Whether the bytes start with something that UTF-8 does not allow and this encoding may.
fn is_special(bytes: &[u8]) -> bool {
    match bytes {
        [NULL, 0x80, ..] => true,
        [NULL, rest @ ..] => is_end(rest),
        [SURROGATE, 0xa0..=0xbf, 0x80..=0xbf, ..] => true,
        [SURROGATE, 0xa0..=0xbf, rest @ ..] | [SURROGATE, rest @ ..] => is_end(rest),
        _ => false,
    }
}

/// Decodes a special sequence. Returns the character and the number of bytes.
fn decode_special(bytes: &[u8]) -> Option<(char, usize)> {
    match *bytes {
        [NULL, _, ..] => Some(('\0', 2)),
        [
            SURROGATE,
            second @ 0xa0..=0xaf,
            third @ 0x80..=0xbf,
            SURROGATE,
            fifth @ 0xb0..=0xbf,
            last,
            ref rest @ ..,
        ] if matches!(last, 0x80..=0xbf) || last == b'\n' && rest.is_empty() => {
            let high = u32::from(second & 0x0f) << 16 | u32::from(third & 0x3f) << 10;
            let low = u32::from(fifth & 0x0f) << 6 | u32::from(last & 0x3f);
            Some((char::from_u32(0x10000 + high + low)?, 6))
        }
        _ => None,
    }
}
