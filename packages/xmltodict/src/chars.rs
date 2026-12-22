//! Which characters XML allows where.

/// Bytes to look at in the text of an element.
pub const IN_TEXT: u8 = 1;
/// Bytes to look at in the value of an attribute.
pub const IN_VALUE: u8 = 2;
/// Bytes to look at in comments, CDATA sections and processing instructions.
pub const IN_RAW: u8 = 4;
/// Bytes to look at when text is written.
pub const WHEN_WRITING: u8 = 8;
const NAME_START: u8 = 16;
const NAME: u8 = 32;

static BYTES: [u8; 256] = classes();

const fn classes() -> [u8; 256] {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        table[byte] = match byte as u8 {
            b'\t' | b'\n' => IN_VALUE | WHEN_WRITING,
            0..0x20 | 0xEF => IN_TEXT | IN_VALUE | IN_RAW | WHEN_WRITING,
            b'<' | b'&' => IN_TEXT | IN_VALUE | WHEN_WRITING,
            b'>' | b'"' => WHEN_WRITING,
            b']' => IN_TEXT,
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b':' => NAME_START | NAME,
            b'0'..=b'9' | b'-' | b'.' => NAME,
            _ => 0,
        };
        byte += 1;
    }
    table
}

/// Finds the next byte of one of the classes.
pub fn find(text: &str, from: usize, class: u8) -> Option<usize> {
    let bytes = text.as_bytes().get(from..)?;
    let found = bytes
        .iter()
        .position(|&byte| BYTES[usize::from(byte)] & class != 0)?;
    Some(from + found)
}

/// Whether the character at this place, which starts with the byte 0xEF, is one that XML forbids.
pub fn is_noncharacter(text: &str, at: usize) -> bool {
    matches!(
        text.as_bytes().get(at..at + 3),
        Some([0xEF, 0xBF, 0xBE | 0xBF])
    )
}

/// The length of the name at the start of the text. Names with rare letters end early and are left to Python.
pub fn name_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let is_name = |&byte: &u8| BYTES[usize::from(byte)] & NAME != 0;
    let ascii = bytes.iter().position(|byte| !is_name(byte));
    let ascii = ascii.unwrap_or(bytes.len());
    let starts_well = |byte: &u8| BYTES[usize::from(*byte)] & NAME_START != 0;
    match bytes.get(ascii) {
        Some(0x80..) => text
            .char_indices()
            .find(|&(at, letter)| !is_name_letter(letter, at == 0))
            .map_or(text.len(), |(at, _)| at),
        _ if bytes.first().is_some_and(starts_well) => ascii,
        _ => 0,
    }
}

fn is_name_letter(letter: char, first: bool) -> bool {
    match u8::try_from(letter) {
        Ok(byte) if byte.is_ascii() => {
            BYTES[usize::from(byte)] & if first { NAME_START } else { NAME } != 0
        }
        _ => matches!(letter,
            'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ı' | 'Ё'..='Ќ' | 'Ў'..='я' | 'ё'..='ќ' | 'α'..='ώ'
            | 'ぁ'..='ゔ' | 'ァ'..='ヺ' | '一'..='龥' | '가'..='힣'),
    }
}

/// Whether Python counts the character as white space.
pub fn is_space(letter: char) -> bool {
    letter.is_whitespace() || ('\x1c'..='\x1f').contains(&letter)
}
