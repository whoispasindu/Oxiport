//! HTML tags with attributes, as the regular expressions of `helpers.py` see them.

use crate::chars::is_space;
use crate::text::{byte_at, run};

const DONE: u16 = 1;
const SPACE: u16 = 2;
const NAME: u16 = 4;
const NAME_SPACE: u16 = 8;
const EQUAL: u16 = 16;
const VALUE: u16 = 32;
const SINGLE: u16 = 64;
const DOUBLE: u16 = 128;
const TAIL: u16 = 256;
const SLASH: u16 = 512;
const COMPLETE: u16 = DONE | NAME | VALUE;

/// The end of a tag name that starts at an index.
pub fn name_end(src: &str, start: usize) -> Option<usize> {
    byte_at(src, start).filter(u8::is_ascii_alphabetic)?;
    let length = run(src, start, |byte| {
        byte.is_ascii_alphanumeric() || byte == b'-'
    });
    Some(start + length)
}

/// The length of the attributes and of the `>` that comes after them.
///
/// Some characters can belong to a value or come between two attributes, so this follows all possibilities at once.
pub fn tag_end(text: &str, is_block: bool) -> Option<usize> {
    let mut states = DONE;
    for (index, letter) in text.char_indices() {
        if letter == '>' && states & (COMPLETE | TAIL | SLASH) != 0 {
            return Some(index + 1);
        }
        states = follow(states, letter, is_block);
        if states == 0 {
            return None;
        }
    }
    None
}

fn follow(states: u16, letter: char, is_block: bool) -> u16 {
    let has = |wanted: u16| states & wanted != 0;
    let when = |condition: bool, next: u16| if condition { next } else { 0 };
    let is_space = is_space(letter);
    let is_start = letter.is_ascii_alphabetic() || matches!(letter, '_' | ':');
    let is_name = is_start || letter.is_ascii_digit() || matches!(letter, '.' | '-');
    let is_value = !matches!(letter, ' ' | '!' | '"' | '\'' | '=' | '<' | '>' | '`');
    let is_tail = if is_block {
        matches!(letter, ' ' | '\t')
    } else {
        is_space
    };
    when(has(SINGLE), if letter == '\'' { DONE } else { SINGLE })
        | when(has(DOUBLE), if letter == '"' { DONE } else { DOUBLE })
        | when(is_space && has(COMPLETE | SPACE), SPACE)
        | when(is_space && has(NAME | NAME_SPACE), NAME_SPACE)
        | when(is_space && has(EQUAL), EQUAL)
        | when(is_start && has(SPACE), NAME)
        | when(is_name && has(NAME), NAME)
        | when(letter == '=' && has(NAME | NAME_SPACE), EQUAL)
        | when(is_value && has(EQUAL | VALUE), VALUE)
        | when(letter == '\'' && has(EQUAL), SINGLE)
        | when(letter == '"' && has(EQUAL), DOUBLE)
        | when(is_tail && has(COMPLETE | TAIL), TAIL)
        | when(!is_block && letter == '/' && has(COMPLETE | TAIL), SLASH)
}
