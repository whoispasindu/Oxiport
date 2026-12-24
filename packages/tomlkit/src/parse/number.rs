//! Numbers.

use crate::tree::{Done, Kind, NotMine, Number};

/// The most digits that Python always reads. It can be told to read no more than 640.
const MOST_DIGITS: usize = 600;

/// `Parser._parse_number`.
pub fn read(raw: &str) -> Done<Kind<'_>> {
    let unsigned = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    let base = match unsigned.get(..2) {
        Some("0b") => 2,
        Some("0o") => 8,
        Some("0x") => 16,
        _ => return decimal(raw, unsigned),
    };
    if raw.len() != unsigned.len() {
        return Err(NotMine);
    }
    let digits = clean(unsigned.get(2..).unwrap_or_default(), base)?;
    whole(&digits, base, raw)
}

/// Takes the underscores out, which must stand between two digits.
fn clean(text: &str, base: u32) -> Done<String> {
    let mut made = String::with_capacity(text.len());
    let mut was_digit = false;
    for letter in text.chars() {
        let is_digit = letter.is_digit(base);
        match letter {
            '_' if was_digit => {}
            _ if is_digit => made.push(letter),
            _ => return Err(NotMine),
        }
        was_digit = is_digit;
    }
    if was_digit { Ok(made) } else { Err(NotMine) }
}

fn sign(raw: &str) -> &'static str {
    if raw.starts_with('-') { "-" } else { "" }
}

fn whole<'a>(digits: &str, base: u32, raw: &'a str) -> Done<Kind<'a>> {
    if digits.len() > MOST_DIGITS {
        return Err(NotMine);
    }
    let signed = format!("{}{digits}", sign(raw));
    let number = match i64::from_str_radix(&signed, base) {
        Ok(number) => Number::Small(number),
        Err(_) => Number::Big(signed, base),
    };
    Ok(Kind::Integer(number, raw))
}

fn decimal<'a>(raw: &'a str, unsigned: &str) -> Done<Kind<'a>> {
    let special = match unsigned {
        "inf" => Some(f64::INFINITY),
        "nan" => Some(f64::NAN),
        _ => None,
    };
    if let Some(number) = special {
        let number = if raw.starts_with('-') {
            -number
        } else {
            number
        };
        return Ok(Kind::Float(number, raw));
    }
    let (front, power) = match unsigned.split_once(['e', 'E']) {
        Some((front, power)) => (front, Some(power)),
        None => (unsigned, None),
    };
    let (front, fraction) = match front.split_once('.') {
        Some((front, fraction)) => (front, Some(fraction)),
        None => (front, None),
    };
    let digits = clean(front, 10)?;
    if front.len() > 1 && front.starts_with('0') {
        return Err(NotMine);
    }
    if fraction.is_none() && power.is_none() {
        return whole(&digits, 10, raw);
    }
    let mut text = format!("{}{digits}", sign(raw));
    if let Some(fraction) = fraction {
        text.push('.');
        text.push_str(&clean(fraction, 10)?);
    }
    if let Some(power) = power {
        let digits = power.strip_prefix(['+', '-']).unwrap_or(power);
        text.push('e');
        text.push_str(sign(power));
        text.push_str(&clean(digits, 10)?);
    }
    let number = text.parse().map_err(|_| NotMine)?;
    Ok(Kind::Float(number, raw))
}

/// Whether an integer has a sign and only digits behind it, of which the original keeps a note.
pub fn has_plain_sign(raw: &str) -> bool {
    let digits = raw.strip_prefix(['+', '-']);
    digits.is_some_and(|digits| digits.bytes().all(|byte| byte.is_ascii_digit()))
}
