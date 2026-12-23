//! What Python thinks of single characters.

use std::sync::OnceLock;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyString;

/// The four quotes that can surround a string.
pub const QUOTES: [char; 4] = ['"', '\'', '“', '”'];

const ALPHA: u8 = 1;
const DIGIT: u8 = 2;
const ALNUM: u8 = 4;
const BLOCK: usize = 256;

type Block = Box<[u8]>;

static BLOCKS: [OnceLock<Block>; 0x11_0000 / BLOCK] =
    [const { OnceLock::new() }; 0x11_0000 / BLOCK];

fn ask(py: Python<'_>, block: usize) -> PyResult<Block> {
    (block * BLOCK..(block + 1) * BLOCK)
        .map(|code| {
            let Some(letter) = u32::try_from(code).ok().and_then(char::from_u32) else {
                return Ok(0);
            };
            let text = PyString::new(py, letter.encode_utf8(&mut [0; 4]));
            let mut flags = 0;
            for (method, flag) in [
                (intern!(py, "isalpha"), ALPHA),
                (intern!(py, "isdigit"), DIGIT),
                (intern!(py, "isalnum"), ALNUM),
            ] {
                if text.call_method0(method)?.is_truthy()? {
                    flags |= flag;
                }
            }
            Ok(flags)
        })
        .collect()
}

/// Asks Python about the characters in a text, because the answers depend on its version.
pub fn learn(py: Python<'_>, text: &[char]) -> PyResult<()> {
    for letter in text.iter().filter(|letter| !letter.is_ascii()) {
        let block = *letter as usize / BLOCK;
        if let Some(slot) = BLOCKS.get(block)
            && slot.get().is_none()
        {
            let answers = ask(py, block)?;
            slot.get_or_init(|| answers);
        }
    }
    Ok(())
}

fn has(letter: char, flag: u8) -> bool {
    let code = letter as usize;
    BLOCKS
        .get(code / BLOCK)
        .and_then(OnceLock::get)
        .and_then(|block| block.get(code % BLOCK))
        .is_some_and(|flags| flags & flag != 0)
}

/// `str.isalpha` of a character that `learn` has seen.
pub fn is_alpha(letter: char) -> bool {
    letter.is_ascii_alphabetic() || !letter.is_ascii() && has(letter, ALPHA)
}

/// `str.isdigit` of a character that `learn` has seen.
pub fn is_digit(letter: char) -> bool {
    letter.is_ascii_digit() || !letter.is_ascii() && has(letter, DIGIT)
}

/// `str.isalnum` of a character that `learn` has seen.
pub fn is_alnum(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || !letter.is_ascii() && has(letter, ALNUM)
}

/// `str.isspace` of a character.
pub fn is_space(letter: char) -> bool {
    matches!(letter,
        '\t'..='\r' | '\x1c'..=' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}'
        | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

/// Whether the character is one of the four quotes.
pub fn is_quote(letter: Option<char>) -> bool {
    letter.is_some_and(|letter| QUOTES.contains(&letter))
}
