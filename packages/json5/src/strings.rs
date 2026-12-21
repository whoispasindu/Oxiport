//! Reading JSON5 string literals and unquoted identifier keys.

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::cursor::{Cursor, Stop};
use crate::text::Text;
use crate::unicode::{self, Group};

/// A string from the document: a slice of it, or new text if it has escapes.
#[derive(Debug)]
pub enum Str<'a> {
    /// Borrowed directly from the source text when no escapes were present.
    Plain(&'a str),
    /// Owned text built when escapes were decoded.
    Built(Text),
}

impl Str<'_> {
    /// Make the Python string.
    pub fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyString>> {
        match self {
            Self::Plain(text) => Ok(PyString::new(py, text)),
            Self::Built(text) => text.to_py(py),
        }
    }
}

/// Read a single- or double-quoted string starting at the opening quote.
pub fn string<'a>(cur: &mut Cursor<'a>, strict: bool) -> Result<Str<'a>, Stop> {
    let (quote, quote_byte) = match cur.next() {
        Some('\'') => ('\'', b'\''),
        Some('"') => ('"', b'"'),
        _ => return cur.fail(),
    };
    let mut built: Option<Text> = None;
    let mut seg_start = cur.pos();
    loop {
        skip_plain(cur, quote_byte, strict);
        match cur.peek() {
            Some(ch) if ch == quote => {
                let tail = cur.since(seg_start);
                cur.next();
                return Ok(finish_str(built, tail));
            }
            Some('\\') => {
                let chunk = cur.since(seg_start);
                let text = built.get_or_insert_with(Text::default);
                text.push_str(chunk);
                cur.next();
                escape(cur, text)?;
                seg_start = cur.pos();
            }
            _ => return cur.fail(),
        }
    }
}

/// Read an unquoted JSON5 identifier.
pub fn identifier<'a>(cur: &mut Cursor<'a>) -> Result<Str<'a>, Stop> {
    let start = cur.pos();
    let mut built = match read_id_start(cur)? {
        IdStart::Plain => None,
        IdStart::Unit(unit) => {
            let mut text = Text::default();
            text.push_unit(unit);
            Some(text)
        }
        IdStart::None => return Err(Stop::Syntax),
    };
    let mut seg_start = if built.is_some() { cur.pos() } else { start };
    loop {
        cur.skip_bytes(is_ascii_id_continue);
        match cur.peek() {
            Some('\\') => {
                let chunk = cur.since(seg_start);
                if let Some(unit) = try_unicode_escape(cur) {
                    let text = built.get_or_insert_with(Text::default);
                    text.push_str(chunk);
                    text.push_unit(unit);
                    seg_start = cur.pos();
                } else {
                    cur.mark_next();
                    return Ok(finish_str(built, chunk));
                }
            }
            Some(ch) if ch >= '\u{0080}' && is_non_ascii_continue(ch)? => {
                cur.next();
            }
            _ => {
                cur.mark_next();
                return Ok(finish_str(built, cur.since(seg_start)));
            }
        }
    }
}

/// Report whether an identifier can start here, without advancing the cursor.
pub fn starts_identifier(cur: &mut Cursor<'_>) -> Result<bool, Stop> {
    let start = cur.pos();
    let farthest = cur.farthest();
    match cur.peek() {
        Some(ch) if is_ascii_id_start(ch) => Ok(true),
        Some('\\') => {
            if try_unicode_escape(cur).is_some() {
                cur.go_to(start);
                cur.forget_marks(farthest);
                Ok(true)
            } else {
                cur.mark_next();
                Ok(false)
            }
        }
        Some(ch) if ch >= '\u{0080}' && unicode::group(ch)? == Group::Start => Ok(true),
        _ => {
            cur.mark_next();
            Ok(false)
        }
    }
}

enum IdStart {
    Plain,
    Unit(u16),
    None,
}

fn read_id_start(cur: &mut Cursor<'_>) -> Result<IdStart, Stop> {
    match cur.peek() {
        Some(ch) if is_ascii_id_start(ch) => {
            cur.next();
            Ok(IdStart::Plain)
        }
        Some('\\') => match try_unicode_escape(cur) {
            Some(unit) => Ok(IdStart::Unit(unit)),
            None => {
                cur.mark_next();
                Ok(IdStart::None)
            }
        },
        Some(ch) if ch >= '\u{0080}' && unicode::group(ch)? == Group::Start => {
            cur.next();
            Ok(IdStart::Plain)
        }
        _ => {
            cur.mark_next();
            Ok(IdStart::None)
        }
    }
}

fn skip_plain(cur: &mut Cursor<'_>, quote_byte: u8, strict: bool) {
    if strict {
        cur.skip_bytes(|byte| {
            byte != quote_byte && byte != b'\\' && byte != b'\r' && byte != b'\n'
        });
    } else {
        cur.skip_bytes(|byte| byte != quote_byte && byte != b'\\');
    }
}

fn finish_str<'a>(built: Option<Text>, tail: &'a str) -> Str<'a> {
    match built {
        None => Str::Plain(tail),
        Some(mut text) => {
            text.push_str(tail);
            Str::Built(text)
        }
    }
}

fn escape(cur: &mut Cursor<'_>, out: &mut Text) -> Result<(), Stop> {
    let Some(ch) = cur.peek() else {
        return cur.fail();
    };
    if let Some(mapped) = simple_escape(ch) {
        cur.next();
        out.push_char(mapped);
        return Ok(());
    }
    match ch {
        '0' => zero_escape(cur, out),
        '1'..='9' => cur.fail(),
        'x' => hex_escape(cur, out, 2),
        'u' => hex_escape(cur, out, 4),
        '\r' => {
            cur.next();
            if cur.peek() == Some('\n') {
                cur.next();
            }
            Ok(())
        }
        '\n' | '\u{2028}' | '\u{2029}' => {
            cur.next();
            Ok(())
        }
        _ => {
            cur.next();
            out.push_char(ch);
            Ok(())
        }
    }
}

fn simple_escape(ch: char) -> Option<char> {
    match ch {
        'b' => Some('\x08'),
        'f' => Some('\x0c'),
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        'v' => Some('\x0b'),
        '\'' | '"' | '\\' => Some(ch),
        _ => None,
    }
}

fn zero_escape(cur: &mut Cursor<'_>, out: &mut Text) -> Result<(), Stop> {
    cur.next();
    if cur.peek().is_some_and(|ch| ch.is_ascii_digit()) {
        return cur.fail();
    }
    out.push_char('\0');
    Ok(())
}

fn hex_escape(cur: &mut Cursor<'_>, out: &mut Text, digits: usize) -> Result<(), Stop> {
    cur.next();
    out.push_unit(hex_unit(cur, digits)?);
    Ok(())
}

fn try_unicode_escape(cur: &mut Cursor<'_>) -> Option<u16> {
    let start = cur.pos();
    cur.next();
    if !cur.eat('u') {
        cur.go_to(start);
        return None;
    }
    match hex_unit(cur, 4) {
        Ok(unit) => Some(unit),
        Err(_) => {
            cur.go_to(start);
            None
        }
    }
}

fn hex_unit(cur: &mut Cursor<'_>, digits: usize) -> Result<u16, Stop> {
    let mut value: u16 = 0;
    for _ in 0..digits {
        let Some(digit) = cur.peek().and_then(|ch| ch.to_digit(16)) else {
            return cur.fail();
        };
        let Ok(nibble) = u16::try_from(digit) else {
            return cur.fail();
        };
        cur.next();
        value = (value << 4) | nibble;
    }
    Ok(value)
}

fn is_ascii_id_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '$' || ch == '_'
}

fn is_ascii_id_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'$' || byte == b'_'
}

fn is_non_ascii_continue(ch: char) -> Result<bool, Stop> {
    if matches!(ch, '\u{200c}' | '\u{200d}') {
        return Ok(true);
    }
    Ok(matches!(
        unicode::group(ch)?,
        Group::Start | Group::Continue
    ))
}
