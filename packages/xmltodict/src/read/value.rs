//! Line ends, references and forbidden characters in text.

use std::borrow::Cow;

use crate::chars::{IN_RAW, IN_TEXT, IN_VALUE, find, is_noncharacter};
use crate::read::scanner::Odd;

/// Text between tags.
pub fn text(source: &str) -> Result<Cow<'_, str>, Odd> {
    clean(source, IN_TEXT)
}

/// The value of an attribute.
pub fn attribute(source: &str) -> Result<Cow<'_, str>, Odd> {
    clean(source, IN_VALUE)
}

/// Text in which references mean nothing.
pub fn raw(source: &str) -> Result<Cow<'_, str>, Odd> {
    clean(source, IN_RAW)
}

fn clean(source: &str, class: u8) -> Result<Cow<'_, str>, Odd> {
    let mut cleaned = String::new();
    let mut copied = 0;
    let mut from = 0;
    while let Some(at) = find(source, from, class) {
        let rest = source.get(at..).ok_or(Odd)?;
        let (replacement, length) = match rest.as_bytes().first() {
            Some(b']') if !rest.starts_with("]]>") => {
                from = at + 1;
                continue;
            }
            Some(0xEF) if !is_noncharacter(source, at) => {
                from = at + 3;
                continue;
            }
            Some(b'&') => reference(rest)?,
            Some(b'\t' | b'\n') => (' ', 1),
            Some(b'\r') => {
                let line_end = if class == IN_VALUE { ' ' } else { '\n' };
                (line_end, if rest.starts_with("\r\n") { 2 } else { 1 })
            }
            _ => return Err(Odd),
        };
        cleaned.push_str(source.get(copied..at).ok_or(Odd)?);
        cleaned.push(replacement);
        copied = at + length;
        from = copied;
    }
    if copied == 0 {
        return Ok(Cow::Borrowed(source));
    }
    cleaned.push_str(source.get(copied..).ok_or(Odd)?);
    Ok(Cow::Owned(cleaned))
}

fn reference(source: &str) -> Result<(char, usize), Odd> {
    let (name, _) = source
        .get(1..)
        .and_then(|rest| rest.split_once(';'))
        .ok_or(Odd)?;
    let letter = match name {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        _ => numbered(name.strip_prefix('#').ok_or(Odd)?)?,
    };
    Ok((letter, name.len() + 2))
}

fn numbered(number: &str) -> Result<char, Odd> {
    let (digits, radix) = match number.strip_prefix('x') {
        Some(digits) => (digits, 16),
        None => (number, 10),
    };
    if digits.starts_with('+') {
        return Err(Odd);
    }
    let code = u32::from_str_radix(digits, radix).map_err(|_| Odd)?;
    match char::from_u32(code).ok_or(Odd)? {
        '\t' | '\n' | '\r' => char::from_u32(code).ok_or(Odd),
        '\0'..' ' | '\u{FFFE}' | '\u{FFFF}' => Err(Odd),
        letter => Ok(letter),
    }
}
