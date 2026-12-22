//! Turning text into digits.

use crate::chars::info;

/// The key of a phone's keypad for an upper-case letter.
fn key(letter: char) -> Option<u8> {
    Some(match letter {
        'A'..='C' => b'2',
        'D'..='F' => b'3',
        'G'..='I' => b'4',
        'J'..='L' => b'5',
        'M'..='O' => b'6',
        'P'..='S' => b'7',
        'T'..='V' => b'8',
        'W'..='Z' => b'9',
        _ => return None,
    })
}

/// The character in upper case, if it is then an ASCII character.
fn ascii_upper(c: char) -> Option<char> {
    match c {
        '\u{131}' => Some('I'),
        '\u{17f}' => Some('S'),
        _ => c.is_ascii().then(|| c.to_ascii_uppercase()),
    }
}

fn key_or_digit(c: char) -> Option<u8> {
    let c = ascii_upper(c)?;
    key(c).or_else(|| c.is_ascii_digit().then_some(c as u8))
}

/// Whether the text has at least three ASCII letters, which makes it a number such as `1-800-FLOWERS`.
pub fn has_letters(text: &[char]) -> bool {
    text.iter()
        .filter(|c| c.is_ascii_alphabetic())
        .nth(2)
        .is_some()
}

/// Turn letters into digits if the text is a number with letters, and drop everything else.
pub fn normalize(text: &[char]) -> Vec<u8> {
    if has_letters(text) {
        text.iter().filter_map(|&c| key_or_digit(c)).collect()
    } else {
        digits_only(text)
    }
}

/// Keep only the digits, as ASCII digits.
pub fn digits_only(text: &[char]) -> Vec<u8> {
    text.iter()
        .filter_map(|&c| info(c).digit())
        .map(|digit| b'0' + digit)
        .collect()
}

/// Turn all digits into ASCII digits and keep the rest.
pub fn digits_and_others(text: &[char]) -> String {
    text.iter()
        .map(|&c| info(c).digit().map_or(c, |digit| char::from(b'0' + digit)))
        .collect()
}

/// Keep only what can be dialled.
pub fn diallable(text: &[char]) -> String {
    text.iter()
        .filter(|c| c.is_ascii_digit() || matches!(c, '+' | '*' | '#'))
        .collect()
}

/// Turn letters into digits and keep the rest.
pub fn convert_letters(text: &[char]) -> String {
    text.iter()
        .map(|&c| key_or_digit(c).map_or(c, char::from))
        .collect()
}
