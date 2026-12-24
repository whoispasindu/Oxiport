//! `unescape_string` of the tokenizer.

use crate::stop::{Step, decline};

/// The character code of `xHH`, `uHHHH` or `u{H...}` at the start of `text`, and how many characters it takes.
fn code(text: &[char]) -> Option<(u32, usize)> {
    let fixed = |count: usize| {
        let digits = text.get(1..=count)?;
        let value = digits
            .iter()
            .try_fold(0, |value, digit| Some(value * 16 + digit.to_digit(16)?))?;
        Some((value, count + 1))
    };
    match text.first()? {
        'x' => fixed(2),
        'u' => fixed(4).or_else(|| {
            let rest = text.get(2..).filter(|_| text.get(1) == Some(&'{'))?;
            let count = rest.iter().take_while(|c| c.is_ascii_hexdigit()).count();
            let value = rest.iter().take(count).fold(0u32, |value, digit| {
                let digit = digit.to_digit(16).unwrap_or_default();
                value.saturating_mul(16).saturating_add(digit)
            });
            (count > 0 && rest.get(count) == Some(&'}')).then_some((value, count + 3))
        }),
        _ => None,
    }
}

pub fn unescape(source: &str) -> Step<String> {
    let text: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut at = 0;
    while let Some(&letter) = text.get(at) {
        at += 1;
        if letter != '\\' {
            out.push(letter);
            continue;
        }
        match text.get(at) {
            Some('\\') => {
                out.push_str("\\\\");
                at += 1;
            }
            Some('x' | 'u') => {
                let rest = text.get(at..).unwrap_or_default();
                let Some((value, length)) = code(rest) else {
                    return Ok(source.to_owned());
                };
                let is_byte = rest.first() == Some(&'x');
                if value > 0x7E && value <= 0xFF && is_byte {
                    return Ok(source.to_owned());
                }
                if !(0x20..=0x10FFFF).contains(&value) {
                    out.push('\\');
                    out.extend(rest.iter().take(length));
                } else {
                    let Some(found) = char::from_u32(value) else {
                        return decline();
                    };
                    if matches!(found, '"' | '\'' | '\\') {
                        out.push('\\');
                    }
                    out.push(found);
                }
                at += length;
            }
            next => {
                out.push('\\');
                out.extend(next);
                at += usize::from(next.is_some());
            }
        }
    }
    Ok(out)
}
