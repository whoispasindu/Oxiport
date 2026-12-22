//! Turns text back into the bytes of a single-byte encoding.

use crate::chars::CHARACTERS;
use crate::tables::ENCODINGS;

/// Windows-1252 leaves these bytes undefined.
const UNDEFINED: [u8; 5] = [0x81, 0x8d, 0x8f, 0x90, 0x9d];
const LATIN_1: usize = 0;
const WINDOWS_1252: usize = 1;

/// Whether an encoding, given by its number, is among those of a `Summary`.
pub fn is_possible(encodings: u16, number: usize) -> bool {
    encodings & 1 << number != 0
}

/// Whether Latin-1 is among the encodings of a `Summary`.
pub fn is_latin_1(encodings: u16) -> bool {
    is_possible(encodings, LATIN_1)
}

/// Encodes a text whose characters the encoding all has.
pub fn encode(text: &str, number: usize) -> Vec<u8> {
    let characters = &*CHARACTERS;
    text.chars()
        .map(|character| characters.info(character).bytes[number])
        .collect()
}

/// Returns the character that a control character stands for in Windows-1252, or itself if it is undefined there.
pub fn windows_1252(control: char) -> char {
    let index = (control as usize).checked_sub(0x80);
    index
        .and_then(|index| ENCODINGS[WINDOWS_1252].1.chars().nth(index))
        .unwrap_or(control)
}

/// Decodes a Latin-1 text as Windows-1252 instead, unless a byte is undefined.
pub fn latin_1_as_windows_1252(text: &str) -> Option<String> {
    let characters = text.chars().map(|character| match character {
        '\u{80}'..='\u{9f}' if UNDEFINED.contains(&(character as u8)) => None,
        '\u{80}'..='\u{9f}' => Some(windows_1252(character)),
        _ => Some(character),
    });
    characters.collect()
}
