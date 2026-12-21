//! Reading JSON5 numeric literals.

use std::borrow::Cow;

use crate::cursor::{Cursor, Stop};
use crate::strings::starts_identifier;

/// The category of a parsed JSON5 number, matching how it is converted to Python.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A decimal integer.
    Int,
    /// A hexadecimal integer (`0x...`).
    Hex,
    /// A decimal number with a fractional part or exponent.
    Float,
    /// `Infinity` or `NaN` (with optional leading `-`).
    Constant,
}

/// A parsed JSON5 number with its normalised text.
#[derive(Debug)]
pub struct Number<'a> {
    /// Which kind of number was read.
    pub kind: Kind,
    /// Normalised text: no leading `+`, lowercase `0x` and `e`.
    pub text: Cow<'a, str>,
}

/// Read a JSON5 number (decimal, hexadecimal, `Infinity`, or `NaN`).
pub fn number<'a>(cur: &mut Cursor<'a>) -> Result<Number<'a>, Stop> {
    let start = cur.pos();
    let text_start = match cur.peek() {
        Some('-') => {
            cur.next();
            start
        }
        Some('+') => {
            cur.next();
            cur.pos()
        }
        _ => start,
    };
    match cur.peek() {
        Some('0') => zero_or_hex(cur, text_start),
        Some('1'..='9') => {
            cur.skip_bytes(|byte| byte.is_ascii_digit());
            finish_decimal(cur, text_start, false)
        }
        Some('.') => {
            cur.next();
            cur.skip_bytes(|byte| byte.is_ascii_digit());
            finish_decimal(cur, text_start, true)
        }
        Some('I' | 'N') => constant(cur, text_start),
        _ => cur.fail(),
    }
}

fn zero_or_hex<'a>(cur: &mut Cursor<'a>, text_start: usize) -> Result<Number<'a>, Stop> {
    cur.next();
    match cur.peek() {
        Some('x' | 'X') => hex(cur, text_start),
        Some(ch) if ch.is_ascii_digit() => cur.fail(),
        _ => finish_decimal(cur, text_start, false),
    }
}

fn finish_decimal<'a>(
    cur: &mut Cursor<'a>,
    text_start: usize,
    mut is_float: bool,
) -> Result<Number<'a>, Stop> {
    if !is_float && cur.peek() == Some('.') {
        cur.next();
        is_float = true;
        cur.skip_bytes(|byte| byte.is_ascii_digit());
    }
    let mut has_upper_e = false;
    if let Some(exp @ ('e' | 'E')) = cur.peek() {
        cur.next();
        is_float = true;
        has_upper_e = exp == 'E';
        if matches!(cur.peek(), Some('+' | '-')) {
            cur.next();
        }
        cur.skip_bytes(|byte| byte.is_ascii_digit());
    }
    cur.mark();
    if starts_identifier(cur)? {
        return cur.fail();
    }
    let raw = cur.since(text_start);
    let text = if has_upper_e {
        Cow::Owned(raw.replacen('E', "e", 1))
    } else {
        Cow::Borrowed(raw)
    };
    let kind = if is_float { Kind::Float } else { Kind::Int };
    Ok(Number { kind, text })
}

fn hex<'a>(cur: &mut Cursor<'a>, text_start: usize) -> Result<Number<'a>, Stop> {
    let has_upper_x = cur.next() == Some('X');
    let digits_start = cur.pos();
    cur.skip_bytes(|byte| byte.is_ascii_hexdigit());
    cur.mark();
    if cur.pos() == digits_start {
        return Err(Stop::Syntax);
    }
    let raw = cur.since(text_start);
    let text = if has_upper_x {
        Cow::Owned(raw.replacen('X', "x", 1))
    } else {
        Cow::Borrowed(raw)
    };
    Ok(Number {
        kind: Kind::Hex,
        text,
    })
}

fn constant<'a>(cur: &mut Cursor<'a>, text_start: usize) -> Result<Number<'a>, Stop> {
    if cur.eat_word("Infinity") || cur.eat_word("NaN") {
        return Ok(Number {
            kind: Kind::Constant,
            text: Cow::Borrowed(cur.since(text_start)),
        });
    }
    cur.fail()
}
